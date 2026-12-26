//! Partage facultatif des points de l'étape 2 bis, après leur application au projet.
//!
//! `prepare` calcule le lot sans réseau. Seul `send` se connecte, sur demande explicite,
//! et envoie exactement le lot annoncé à l'écran. Aucun renvoi automatique.
use crate::dust::{Bench, Desk, missing, pixels};
use crate::{AppState, native_message::NativeMessages};
use hp_core::UiMessage;
use hp_dust_detect::Model;
use hp_dust_detect::sharing::{Decision, Media, Packet, Unshareable, VERSION, cutouts, packet};
use reqwest::{StatusCode, Url, header};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

const ROUTE: &str = "/v1/feedback";

/// Serveur autorisé pour cette installation. Le jeton ne s'affiche jamais.
#[derive(Clone)]
struct Destination {
    url: Url,
    token: String,
}

/// Lot prêt, gardé tant que la sélection appliquée ne change pas.
pub struct Parcel {
    packet: Packet,
    destination: Destination,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    id: usize,
    decision: Decision,
    /// Place de l'extrait dans l'image, pour le montrer. Elle n'est pas transmise.
    area: [usize; 4],
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "reason")]
pub enum Refusal {
    /// Fichier de configuration illisible ou adresse refusée.
    Config,
    /// Le récepteur ne retrouve pas l'après : le prochain essai enverra les deux extraits,
    /// dont voici le poids.
    Recipe {
        bytes: usize,
    },
    Status {
        status: u16,
    },
    /// Réponse reçue, sans confirmation de la réception.
    Unconfirmed,
    /// Connexion interrompue : la réception reste inconnue.
    Connection,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Reply {
    /// Aucun serveur configuré : ne rien proposer.
    Off,
    /// Le partage peut être proposé.
    Offer,
    Ready {
        points: Vec<Point>,
        model: Model,
        version: &'static str,
        host: String,
        bytes: usize,
    },
    Received {
        already: bool,
    },
    Unavailable(Refusal),
    Unshareable(Unshareable),
}

/// Emplacement déjà utilisé par l'ancienne application ByeByeDonut.
fn config_path(app: &AppHandle) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("BBD_FEEDBACK_CONFIG") {
        return Some(path.into());
    }
    Some(app.path().config_dir().ok()?.join("ByeByeDonut/feedback.json"))
}

impl Destination {
    fn new(url: &str, token: &str) -> Option<Self> {
        let address = Url::parse(url).ok()?;
        let local = matches!(address.host_str()?, "127.0.0.1" | "[::1]");
        let token_ok =
            (32..=128).contains(&token.len()) && token.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c));
        let plain = address.username().is_empty() && address.password().is_none();
        let exact = address.path() == ROUTE && address.query().is_none() && address.fragment().is_none();
        let secure = address.scheme() == "https" || local && address.scheme() == "http";
        (token_ok && plain && exact && secure).then(|| Self {
            url: address,
            token: token.into(),
        })
    }

    fn read(text: &str) -> Option<Self> {
        #[derive(Deserialize)]
        struct Config {
            url: String,
            token: String,
        }
        let config: Config = serde_json::from_str(text).ok()?;
        Self::new(&config.url, &config.token)
    }

    /// `Ok(None)` sans fichier : le partage n'est pas proposé.
    fn configured(path: Option<PathBuf>, testing: bool) -> Result<Option<Self>, Refusal> {
        let Some(path) = path else { return Ok(None) };
        let text = match std::fs::read_to_string(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            other => other.map_err(|_| Refusal::Config)?,
        };
        let destination = Self::read(&text).ok_or(Refusal::Config)?;
        // Un parcours de contrôle ne contacte jamais un vrai serveur.
        Ok((!testing || destination.url.scheme() == "http").then_some(destination))
    }

    fn host(&self) -> String {
        let host = self.url.host_str().unwrap_or_default();
        self.url.port().map_or(host.into(), |port| format!("{host}:{port}"))
    }

    async fn send(&self, packet: &Packet) -> Result<bool, Refusal> {
        // Une liaison montante lente doit pouvoir terminer un gros lot.
        let time = Duration::from_secs(60 + packet.body.len() as u64 / 50_000);
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(30))
            .timeout(time)
            .build()
            .map_err(|_| Refusal::Connection)?;
        let response = client
            .post(self.url.clone())
            .header(header::USER_AGENT, format!("ByeByeDonut/{VERSION}"))
            .header(header::ACCEPT, "application/json")
            .header(header::CONTENT_TYPE, packet.media.name())
            .bearer_auth(&self.token)
            .body(packet.body.clone())
            .send()
            .await
            .map_err(|_| Refusal::Connection)?;
        let status = response.status();
        if packet.media == Media::Recipe
            && matches!(
                status,
                StatusCode::UNSUPPORTED_MEDIA_TYPE | StatusCode::UNPROCESSABLE_ENTITY
            )
        {
            return Err(Refusal::Recipe { bytes: 0 });
        }
        if !matches!(status, StatusCode::OK | StatusCode::CREATED) {
            return Err(Refusal::Status {
                status: status.as_u16(),
            });
        }
        #[derive(Deserialize)]
        struct Receipt {
            received: bool,
        }
        let body = response.bytes().await.map_err(|_| Refusal::Connection)?;
        match serde_json::from_slice(&body) {
            Ok(Receipt { received: true }) => Ok(status == StatusCode::OK),
            _ => Err(Refusal::Unconfirmed),
        }
    }
}

/// Lot de la sélection appliquée. Les réglages non appliqués ne se partagent pas.
fn pack(bench: &Bench, recipe: bool) -> Result<Result<(Vec<Point>, Packet), Unshareable>, UiMessage> {
    let session = bench.applied_session().ok_or_else(missing)?;
    let source = pixels(bench.source().image())?;
    Ok(cutouts(session, &source).and_then(|list| {
        let packet = packet(session, &source, bench.corrected(), &list, recipe)?;
        let points = list.iter().map(|c| Point {
            id: c.id,
            decision: c.decision(),
            area: [c.left, c.top, c.width(), c.height()],
        });
        Ok((points.collect(), packet))
    }))
}

fn offer_now(desk: &RwLock<Desk>) -> Result<Reply, UiMessage> {
    let desk = desk.read().expect("verrou");
    let bench = desk.bench().ok_or_else(missing)?;
    let session = bench.applied_session().ok_or_else(missing)?;
    Ok(match cutouts(session, &pixels(bench.source().image())?) {
        Ok(_) => Reply::Offer,
        Err(why) => Reply::Unshareable(why),
    })
}

fn prepare_now(desk: &RwLock<Desk>, destination: Destination) -> Result<Reply, UiMessage> {
    let mut desk = desk.write().expect("verrou");
    let bench = desk.bench().ok_or_else(missing)?;
    let model = bench.applied_session().ok_or_else(missing)?.options().model;
    let (points, packet) = match pack(bench, true)? {
        Ok(ready) => ready,
        Err(why) => return Ok(Reply::Unshareable(why)),
    };
    let reply = Reply::Ready {
        points,
        model,
        version: VERSION,
        host: destination.host(),
        bytes: packet.body.len(),
    };
    desk.parcel = Some(Arc::new(Parcel { packet, destination }));
    Ok(reply)
}

/// Préparer les deux extraits de chaque point pour un nouvel essai, encore à demander.
fn fall_back(desk: &RwLock<Desk>, refused: Arc<Parcel>) -> Result<Reply, UiMessage> {
    let mut desk = desk.write().expect("verrou");
    let same = desk.parcel.as_ref().is_some_and(|p| Arc::ptr_eq(p, &refused));
    let bench = desk.bench().filter(|_| same).ok_or_else(missing)?;
    let packet = match pack(bench, false)? {
        Ok((_, packet)) => packet,
        Err(why) => return Ok(Reply::Unshareable(why)),
    };
    let bytes = packet.body.len();
    let destination = refused.destination.clone();
    desk.parcel = Some(Arc::new(Parcel { packet, destination }));
    Ok(Reply::Unavailable(Refusal::Recipe { bytes }))
}

async fn send_now(desk: Arc<RwLock<Desk>>) -> Result<Reply, UiMessage> {
    let parcel = desk.read().expect("verrou").parcel.clone().ok_or_else(missing)?;
    match parcel.destination.send(&parcel.packet).await {
        Ok(already) => {
            let mut desk = desk.write().expect("verrou");
            if desk.parcel.as_ref().is_some_and(|p| Arc::ptr_eq(p, &parcel)) {
                desk.parcel = None;
            }
            Ok(Reply::Received { already })
        }
        Err(Refusal::Recipe { .. }) => off_thread(move || fall_back(&desk, parcel)).await,
        Err(why) => Ok(Reply::Unavailable(why)),
    }
}

async fn off_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, UiMessage> + Send + 'static,
) -> Result<T, UiMessage> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    /// Savoir si la question peut être posée. Aucun lot, aucune connexion.
    Offer,
    /// Calculer le lot et dire ce qu'il contient. Aucune connexion.
    Prepare,
    /// Accord de l'utilisateur : envoyer le lot préparé.
    Send,
}

#[tauri::command(rename = "dust_share")]
pub async fn dust_share_ipc(
    action: Action,
    app: AppHandle,
    state: State<'_, AppState>,
    native_messages: NativeMessages,
) -> Result<Reply, tauri::ipc::InvokeError> {
    let testing = std::env::var_os("HP_AUTOTEST").is_some();
    let destination = Destination::configured(config_path(&app), testing);
    native_messages.reply(share(action, destination, state.dust.clone()).await)
}

async fn share(
    action: Action,
    destination: Result<Option<Destination>, Refusal>,
    desk: Arc<RwLock<Desk>>,
) -> Result<Reply, UiMessage> {
    let destination = match destination {
        Err(why) => return Ok(Reply::Unavailable(why)),
        Ok(None) => return Ok(Reply::Off),
        Ok(Some(destination)) => destination,
    };
    match action {
        Action::Offer => off_thread(move || offer_now(&desk)).await,
        Action::Prepare => off_thread(move || prepare_now(&desk, destination)).await,
        Action::Send => send_now(desk).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dust::tests::{edit, look, state};
    use crate::dust::{Edit, Search, apply};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use tauri::async_runtime::block_on;

    const TOKEN: &str = "tttttttttttttttttttttttttttttttttttttttt";

    /// Récepteur local : rend ces réponses, une par connexion, et garde ce qu'il a reçu.
    struct Server {
        destination: Destination,
        requests: std::thread::JoinHandle<Vec<(String, Vec<u8>)>>,
    }

    fn serve(answers: &'static [(u16, &'static str)]) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}{ROUTE}", listener.local_addr().unwrap());
        let requests = std::thread::spawn(move || {
            let answer = |&(status, body): &(u16, &str)| {
                let (mut stream, _) = listener.accept().unwrap();
                let mut data = vec![];
                let mut part = [0; 65536];
                let (head, start, size) = loop {
                    let n = stream.read(&mut part).unwrap();
                    data.extend(&part[..n]);
                    if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8(data[..end].to_vec()).unwrap().to_lowercase();
                        let length = head.lines().find_map(|l| l.strip_prefix("content-length: "));
                        break (head.clone(), end + 4, length.unwrap().parse::<usize>().unwrap());
                    }
                };
                while data.len() < start + size {
                    let n = stream.read(&mut part).unwrap();
                    assert!(n > 0);
                    data.extend(&part[..n]);
                }
                let length = body.len();
                write!(
                    stream,
                    "HTTP/1.1 {status} -\r\nLocation: /ailleurs\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
                )
                .unwrap();
                (head, data.split_off(start))
            };
            answers.iter().map(answer).collect()
        });
        Server {
            destination: Destination::new(&url, TOKEN).unwrap(),
            requests,
        }
    }

    fn ask(state: &AppState, destination: &Destination, action: Action) -> Reply {
        block_on(share(action, Ok(Some(destination.clone())), state.dust.clone())).unwrap()
    }

    fn applied() -> AppState {
        let state = state();
        look(&state, Search::Open);
        edit(&state, Edit::Enable { id: 1, on: false });
        block_on(apply(&state)).unwrap();
        state
    }

    #[test]
    fn nothing_leaves_before_the_agreement() {
        // Aucun serveur n'écoute : une connexion échouerait.
        let nowhere = Destination::new("http://127.0.0.1:9/v1/feedback", TOKEN).unwrap();
        let state = state();
        look(&state, Search::Open);
        let refused = |action| block_on(share(action, Ok(Some(nowhere.clone())), state.dust.clone())).is_err();
        assert!(refused(Action::Offer) && refused(Action::Prepare) && refused(Action::Send));
        block_on(apply(&state)).unwrap();
        assert_eq!(ask(&state, &nowhere, Action::Offer), Reply::Offer);
        // L'accord porte sur un lot déjà présenté.
        assert!(refused(Action::Send));
        let Reply::Ready {
            points, bytes, host, ..
        } = ask(&state, &nowhere, Action::Prepare)
        else {
            panic!("lot attendu")
        };
        assert_eq!((points.len(), host.as_str()), (2, "127.0.0.1:9"));
        assert!(bytes > 1000);
        assert_eq!(
            ask(&state, &nowhere, Action::Send),
            Reply::Unavailable(Refusal::Connection)
        );
        // Un réglage différent rend le lot caduc.
        edit(&state, Edit::Enable { id: 1, on: false });
        assert!(refused(Action::Offer) && refused(Action::Prepare));
        look(&state, Search::Discard);
        assert!(refused(Action::Send));
        assert_eq!(ask(&state, &nowhere, Action::Offer), Reply::Offer);
        let off = |destination| block_on(share(Action::Offer, destination, state.dust.clone())).unwrap();
        assert_eq!(off(Ok(None)), Reply::Off);
        assert_eq!(off(Err(Refusal::Config)), Reply::Unavailable(Refusal::Config));
    }

    #[test]
    fn the_announced_packet_is_the_one_received() {
        let state = applied();
        let server = serve(&[(201, r#"{"received":true}"#)]);
        let Reply::Ready { points, bytes, .. } = ask(&state, &server.destination, Action::Prepare) else {
            panic!("lot attendu")
        };
        let decisions: Vec<_> = points.iter().map(|p| p.decision).collect();
        assert_eq!(decisions, [Decision::Invalidated, Decision::Validated]);
        let prepared = state.dust.read().unwrap().parcel.clone().unwrap();
        assert_eq!(
            ask(&state, &server.destination, Action::Send),
            Reply::Received { already: false }
        );
        let requests = server.requests.join().unwrap();
        let (head, body) = &requests[0];
        assert!(body.len() == bytes && *body == prepared.packet.body);
        assert!(head.starts_with("post /v1/feedback http/1.1"));
        for line in [
            "user-agent: byebyedonut/4.2",
            "accept: application/json",
            "content-type: application/vnd.byebyedonut.feedback-v1-recipe",
            &format!("authorization: bearer {TOKEN}"),
        ] {
            assert!(head.lines().any(|l| l == line), "{line}");
        }
        assert!(!head.contains("transfer-encoding") && !head.contains("content-encoding"));
        // Le lot reçu ne repart pas.
        assert!(state.dust.read().unwrap().parcel.is_none());
    }

    #[test]
    fn a_failure_keeps_the_packet_for_a_new_request() {
        let state = applied();
        let server = serve(&[
            (302, ""),
            (500, ""),
            (201, r#"{"received":false}"#),
            (422, ""),
            (422, ""),
            (200, r#"{"received":true}"#),
        ]);
        let to = &server.destination;
        let Reply::Ready { bytes: light, .. } = ask(&state, to, Action::Prepare) else {
            panic!("lot attendu")
        };
        let send = || ask(&state, to, Action::Send);
        assert_eq!(send(), Reply::Unavailable(Refusal::Status { status: 302 }));
        assert_eq!(send(), Reply::Unavailable(Refusal::Status { status: 500 }));
        assert_eq!(send(), Reply::Unavailable(Refusal::Unconfirmed));
        let Reply::Unavailable(Refusal::Recipe { bytes: full }) = send() else {
            panic!("recette refusée attendue")
        };
        assert!(full > light);
        // La paire complète n'a pas d'autre repli.
        assert_eq!(send(), Reply::Unavailable(Refusal::Status { status: 422 }));
        assert_eq!(send(), Reply::Received { already: true });
        let sizes: Vec<_> = server.requests.join().unwrap().iter().map(|r| r.1.len()).collect();
        assert_eq!(sizes, [light, light, light, light, full, full]);
    }

    #[test]
    fn only_a_plain_secure_address_is_accepted() {
        let url = "https://www.hellophotons.org/v1/feedback";
        assert_eq!(Destination::new(url, TOKEN).unwrap().host(), "www.hellophotons.org");
        assert!(Destination::new("http://[::1]:8765/v1/feedback", TOKEN).is_some());
        for wrong in [
            "http://www.hellophotons.org/v1/feedback",
            "http://localhost/v1/feedback",
            "https://moi@www.hellophotons.org/v1/feedback",
            "https://www.hellophotons.org/v1/feedback?a=b",
            "https://www.hellophotons.org/v1/feedback#a",
            "https://www.hellophotons.org/v1",
            "ftp://127.0.0.1/v1/feedback",
            "",
        ] {
            assert!(Destination::new(wrong, TOKEN).is_none(), "{wrong}");
        }
        for wrong in ["court", &"é".repeat(20), &"a".repeat(129)] {
            assert!(Destination::new(url, wrong).is_none());
        }
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("feedback.json");
        let read = |testing| Destination::configured(Some(file.clone()), testing);
        assert!(matches!(read(false), Ok(None)));
        std::fs::write(&file, "{}").unwrap();
        assert!(matches!(read(false), Err(Refusal::Config)));
        std::fs::write(&file, format!(r#"{{"url":"{url}","token":"{TOKEN}"}}"#)).unwrap();
        assert!(matches!(read(false), Ok(Some(_))));
        // Un parcours de contrôle ne contacte jamais le vrai serveur.
        assert!(matches!(read(true), Ok(None)));
    }
}
