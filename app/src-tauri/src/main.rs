// Sous Windows, pas de console noire derrière la fenêtre en version finale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    hp_external::initialize();
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--laboratoire")) {
        let code = hellophotons_lib::laboratory::run(std::env::args().skip(2).collect()).unwrap_or_else(|e| {
            eprintln!("Laboratoire — {e}");
            1
        });
        std::process::exit(code);
    }
    hellophotons_lib::run()
}
