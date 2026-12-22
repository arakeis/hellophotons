#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::{env, fs, path::PathBuf, time::Duration};

use tauri::test::{mock_builder, mock_context, noop_assets};
use tauri_plugin_updater::{Error, UpdaterExt};

#[test]
#[ignore = "utilise la fixture générée par scripts/test-signed-update.sh"]
fn verifies_and_installs_only_the_signed_version() {
    let root = PathBuf::from(env::var_os("HP_UPDATE_TEST_DIR").expect("fixture du test de mise à jour"));
    let endpoint = env::var("HP_UPDATE_TEST_ENDPOINT").expect("serveur HTTPS local du test");
    let pem = fs::read(root.join("ca.pem")).unwrap();
    let certificate = reqwest::Certificate::from_pem(&pem).unwrap();
    let pubkey = fs::read_to_string(root.join("updater.key.pub")).unwrap();
    #[cfg(target_os = "macos")]
    let (executable, tracked) = {
        let application = root.join("installed/HelloPhotons - Update smoke.app");
        (
            application.join("Contents/MacOS/hellophotons"),
            application.join("Contents/Info.plist"),
        )
    };
    #[cfg(target_os = "linux")]
    let (executable, tracked) = {
        let appimage = root.join("installed/HelloPhotons.AppImage");
        (appimage.clone(), appimage)
    };
    let initial = fs::read(&tracked).unwrap();
    #[cfg(target_os = "linux")]
    let permissions = fs::metadata(&executable).unwrap().permissions();

    let mut context = mock_context(noop_assets());
    context.config_mut().plugins.0.insert(
        "updater".into(),
        serde_json::json!({
            "pubkey": pubkey.trim(),
            "endpoints": [format!("{endpoint}/valid.json")],
            "requireSignedVersion": true,
        }),
    );
    let app = mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .unwrap();
    let updater = |manifest| {
        let url = format!("{endpoint}/{manifest}.json").parse().unwrap();
        let cert = certificate.clone();
        app.updater_builder()
            .no_proxy()
            .timeout(Duration::from_secs(30))
            .executable_path(&executable)
            .configure_client(move |client| client.tls_certs_only([cert.clone()]))
            .endpoints(vec![url])
            .unwrap()
            .build()
            .unwrap()
    };

    tauri::async_runtime::block_on(async {
        assert!(updater("old").check().await.unwrap().is_none());
        let advertised = updater("wrong-version").check().await.unwrap().unwrap();
        assert!(matches!(
            advertised.download_and_install(|_, _| {}, || {}).await,
            Err(Error::SignedVersionMismatch { .. })
        ));
        let tampered = updater("tampered").check().await.unwrap().unwrap();
        assert!(matches!(
            tampered.download_and_install(|_, _| {}, || {}).await,
            Err(Error::Minisign(_))
        ));
        assert!(
            fs::read(&tracked).unwrap() == initial,
            "Le fichier installé doit être intact."
        );

        let verified = updater("valid").check().await.unwrap().unwrap();
        assert_eq!(verified.version, "0.1.1");
        verified.download_and_install(|_, _| {}, || {}).await.unwrap();
        let installed = fs::read(&tracked).unwrap();
        assert!(
            installed != initial,
            "La mise à jour doit remplacer le fichier installé."
        );
        assert!(executable.is_file());
        #[cfg(target_os = "macos")]
        assert!(String::from_utf8(installed).unwrap().contains("<string>0.1.1</string>"));
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::PermissionsExt;
            assert!(installed == fs::read(root.join("update.AppImage")).unwrap());
            assert_eq!(
                fs::metadata(&executable).unwrap().permissions().mode(),
                permissions.mode()
            );
            assert_ne!(permissions.mode() & 0o111, 0);
        }
    });
}
