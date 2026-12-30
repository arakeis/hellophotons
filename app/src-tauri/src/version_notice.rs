//! Annonces de versions : lecture seule, sans accès au projet ou à l’installeur signé.
use reqwest::{Client, Url, header};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, time::Duration};

const ENDPOINT: &str = "https://www.hellophotons.org/app-versions.json";
const MAX_BYTES: usize = 64 * 1024;
// Le canal est explicite : l’alpha distribuée porte un numéro sans suffixe.
const CHANNEL: Channel = Channel::Alpha;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Alpha,
    Stable,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    schema_version: u32,
    releases: Vec<Release>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Release {
    version: String,
    channel: Channel,
    targets: Vec<String>,
    page_url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Reply {
    Available {
        version: String,
        channel: Channel,
        #[serde(rename = "pageUrl")]
        page_url: String,
        remind: bool,
    },
    Current,
    Unsupported,
    Unavailable,
}

fn official_page(value: &str) -> bool {
    Url::parse(value).is_ok_and(|url| {
        url.scheme() == "https"
            && matches!(url.host_str(), Some("www.hellophotons.org" | "hellophotons.org"))
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
            && ![".exe", ".dmg", ".deb", ".appimage", ".zip", ".gz"]
                .iter()
                .any(|suffix| url.path().to_ascii_lowercase().ends_with(suffix))
    })
}

fn target() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some("darwin-aarch64"),
        ("macos", "x86_64") => Some("darwin-x86_64"),
        ("windows", "x86_64") => Some("windows-x86_64"),
        ("linux", "x86_64") => Some("linux-x86_64"),
        _ => None,
    }
}

fn select(bytes: &[u8], installed: &Version, channel: Channel, target: &str) -> Result<Reply, ()> {
    if bytes.len() > MAX_BYTES {
        return Err(());
    }
    let manifest: Manifest = serde_json::from_slice(bytes).map_err(|_| ())?;
    if manifest.schema_version != 1 {
        return Err(());
    }
    let mut seen = HashSet::new();
    let mut selected: Option<(Version, Release)> = None;
    for release in manifest.releases {
        let version = Version::parse(&release.version).map_err(|_| ())?;
        if !official_page(&release.page_url)
            || release.targets.is_empty()
            || (release.channel == Channel::Stable && !version.pre.is_empty())
        {
            return Err(());
        }
        for value in &release.targets {
            if !matches!(
                value.as_str(),
                "darwin-aarch64" | "darwin-x86_64" | "windows-x86_64" | "linux-x86_64"
            ) || !seen.insert((release.channel, value.clone()))
            {
                return Err(());
            }
        }
        if !release.targets.iter().any(|value| value == target)
            || (channel == Channel::Stable && release.channel != Channel::Stable)
        {
            continue;
        }
        if selected
            .as_ref()
            .is_none_or(|(old, _)| version.cmp_precedence(old).is_gt())
        {
            selected = Some((version, release));
        }
    }
    Ok(match selected {
        Some((version, release)) if version.cmp_precedence(installed).is_gt() => Reply::Available {
            version: release.version,
            channel: release.channel,
            page_url: release.page_url,
            remind: true,
        },
        Some(_) => Reply::Current,
        None => Reply::Unsupported,
    })
}

async fn fetch(client: &Client, url: &str, installed: &Version, channel: Channel, target: &str) -> Result<Reply, ()> {
    let mut response = client
        .get(url)
        .header(header::ACCEPT, "application/json")
        .header(header::CACHE_CONTROL, "no-cache")
        .send()
        .await
        .map_err(|_| ())?;
    if response.status() != reqwest::StatusCode::OK
        || !response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| {
                v.split(';')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .eq_ignore_ascii_case("application/json")
            })
        || response.content_length().is_some_and(|size| size > MAX_BYTES as u64)
    {
        return Err(());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| ())? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err(());
        }
        bytes.extend_from_slice(&chunk);
    }
    select(&bytes, installed, channel, target)
}

fn testing() -> bool {
    std::env::var_os("HP_AUTOTEST").is_some() || std::env::var_os("HP_UI_CONTRACT").is_some()
}

#[tauri::command]
pub fn version_notice_enabled() -> bool {
    !testing()
}

#[tauri::command]
pub async fn check_version_notice(app: tauri::AppHandle, dismissed_version: Option<String>) -> Reply {
    if testing() {
        // Réponses réservées aux contrôles locaux ; aucun endpoint de test configurable.
        return reminder(
            match std::env::var("HP_VERSION_NOTICE_SCENARIO").as_deref() {
                Ok("available") => Reply::Available {
                    version: "0.4.0".into(),
                    channel: Channel::Alpha,
                    page_url: "https://www.hellophotons.org/#alpha".into(),
                    remind: true,
                },
                Ok("current") => Reply::Current,
                Ok("unsupported") => Reply::Unsupported,
                _ => Reply::Unavailable,
            },
            dismissed_version.as_deref(),
        );
    }
    let Some(target) = target() else {
        return Reply::Unsupported;
    };
    let Ok(client) = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(8))
        .build()
    else {
        return Reply::Unavailable;
    };
    // Le délai couvre également la lecture du corps, même sur une réponse fractionnée.
    let reply = tokio::time::timeout(
        Duration::from_secs(8),
        fetch(&client, ENDPOINT, &app.package_info().version, CHANNEL, target),
    )
    .await
    .ok()
    .and_then(Result::ok)
    .unwrap_or(Reply::Unavailable);
    reminder(reply, dismissed_version.as_deref())
}

fn reminder(mut reply: Reply, dismissed: Option<&str>) -> Reply {
    if let Reply::Available { version, remind, .. } = &mut reply
        && let (Ok(version), Some(Ok(dismissed))) = (Version::parse(version), dismissed.map(Version::parse))
    {
        *remind = version.cmp_precedence(&dismissed).is_gt();
    }
    reply
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const TARGET: &str = "darwin-aarch64";
    fn manifest(version: &str, channel: &str) -> serde_json::Value {
        json!({"schemaVersion":1,"releases":[{"version":version,"channel":channel,"targets":[TARGET],"pageUrl":"https://www.hellophotons.org/#alpha"}]})
    }
    fn reply(value: &serde_json::Value, installed: &str, channel: Channel) -> Result<Reply, ()> {
        select(
            &serde_json::to_vec(value).unwrap(),
            &Version::parse(installed).unwrap(),
            channel,
            TARGET,
        )
    }
    #[test]
    fn compares_precedence_without_build_metadata() {
        for (new, old, available) in [
            ("0.10.0", "0.9.0", true),
            ("0.4.0-alpha.10", "0.4.0-alpha.2", true),
            ("0.4.0", "0.4.0-rc.1", true),
            ("0.3.0", "0.3.0", false),
            ("0.2.0", "0.3.0", false),
            ("0.3.0+build2", "0.3.0+build1", false),
        ] {
            assert_eq!(
                matches!(
                    reply(&manifest(new, "alpha"), old, Channel::Alpha).unwrap(),
                    Reply::Available { .. }
                ),
                available
            );
        }
    }
    #[test]
    fn channels_targets_and_partial_publication() {
        let alpha = manifest("0.4.0", "alpha");
        assert_eq!(reply(&alpha, "0.3.0", Channel::Stable), Ok(Reply::Unsupported));
        let mut both = manifest("0.4.0", "stable");
        both["releases"]
            .as_array_mut()
            .unwrap()
            .push(alpha["releases"][0].clone());
        assert!(matches!(
            reply(&both, "0.3.0", Channel::Alpha),
            Ok(Reply::Available {
                channel: Channel::Stable,
                ..
            })
        ));
        both["releases"][0]["targets"] = json!(["windows-x86_64"]);
        assert!(matches!(reply(&both, "0.3.0", Channel::Stable), Ok(Reply::Unsupported)));
        assert!(reply(&manifest("0.4.0-rc.1", "stable"), "0.3.0", Channel::Alpha).is_err());
    }
    #[test]
    fn rejects_invalid_contracts_and_links() {
        for url in [
            "http://www.hellophotons.org/",
            "https://hellophotons.org.evil.test/",
            "https://x@hellophotons.org/",
            "https://hellophotons.org:444/",
            "file:///tmp/app",
            "https://hellophotons.org/app.exe",
        ] {
            let mut value = manifest("0.4.0", "alpha");
            value["releases"][0]["pageUrl"] = json!(url);
            assert!(reply(&value, "0.3.0", Channel::Alpha).is_err(), "{url}");
        }
        let mut value = manifest("v0.4.0", "alpha");
        assert!(reply(&value, "0.3.0", Channel::Alpha).is_err());
        value = manifest("0.4.0", "alpha");
        value["schemaVersion"] = json!(2);
        assert!(reply(&value, "0.3.0", Channel::Alpha).is_err());
        value = manifest("0.4.0", "alpha");
        let duplicate = value["releases"][0].clone();
        value["releases"].as_array_mut().unwrap().push(duplicate);
        assert!(reply(&value, "0.3.0", Channel::Alpha).is_err());
        assert!(
            select(
                &vec![b' '; MAX_BYTES + 1],
                &Version::new(0, 3, 0),
                Channel::Alpha,
                TARGET
            )
            .is_err()
        );
        assert_eq!(
            reply(&json!({"schemaVersion":1,"releases":[]}), "0.3.0", Channel::Alpha),
            Ok(Reply::Unsupported)
        );
    }
    #[tokio::test]
    async fn network_responses_are_bounded_and_never_redirected() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let body = serde_json::to_string(&manifest("0.4.0", "alpha")).unwrap();
        for (status, content_type, body, length, ok) in [
            ("200 OK", "application/json; charset=utf-8", body.clone(), true, true),
            ("404 Not Found", "application/json", body.clone(), true, false),
            ("302 Found", "application/json", body.clone(), true, false),
            ("500 Error", "application/json", body.clone(), true, false),
            ("200 OK", "text/html", body.clone(), true, false),
            ("200 OK", "application/json", "{".into(), true, false),
            ("200 OK", "application/json", " ".repeat(MAX_BYTES + 1), true, false),
            ("200 OK", "application/json", " ".repeat(MAX_BYTES + 1), false, false),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}", listener.local_addr().unwrap());
            let server = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                let mut request = [0; 4096];
                let _ = socket.read(&mut request);
                let length = if length {
                    format!("Content-Length: {}\r\n", body.len())
                } else {
                    String::new()
                };
                let _ = write!(
                    socket,
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\n{length}Location: http://127.0.0.1:1/\r\nConnection: close\r\n\r\n{body}"
                );
            });
            let client = Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(2))
                .build()
                .unwrap();
            assert_eq!(
                fetch(&client, &address, &Version::new(0, 3, 0), Channel::Alpha, TARGET)
                    .await
                    .is_ok(),
                ok
            );
            server.join().unwrap();
        }
    }
    #[test]
    fn website_manifest_is_accepted() {
        assert_eq!(
            select(
                include_bytes!("../../../website/app-versions.json"),
                &Version::parse(env!("CARGO_PKG_VERSION")).unwrap(),
                Channel::Alpha,
                TARGET
            ),
            Ok(Reply::Current)
        );
    }
    #[test]
    fn dismissed_version_only_reminds_when_a_higher_version_arrives() {
        let value = reply(&manifest("0.4.0", "alpha"), "0.3.0", Channel::Alpha).unwrap();
        for (dismissed, expected) in [("0.4.0", false), ("0.5.0", false), ("0.3.1", true), ("invalid", true)] {
            assert!(matches!(reminder(value.clone(),Some(dismissed)),Reply::Available{remind,..} if remind==expected));
        }
    }
    #[tokio::test]
    async fn stalled_body_is_cancelled_within_the_total_deadline() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let _ = socket.read(&mut request);
            let _ = write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 100\r\n\r\n{{"
            );
            std::thread::sleep(Duration::from_millis(100));
        });
        let client = Client::new();
        assert!(
            tokio::time::timeout(
                Duration::from_millis(30),
                fetch(&client, &address, &Version::new(0, 3, 0), Channel::Alpha, TARGET)
            )
            .await
            .is_err()
        );
        server.join().unwrap();
    }
}
