use assisted_specialist::{server, store::Store};
use std::{path::PathBuf, process::exit, sync::Arc, sync::Mutex};

fn main() {
    let port: u16 = match std::env::var("PORT") {
        Ok(p) => p.parse().unwrap_or_else(|_| {
            eprintln!("PORT must be a number. Run: PORT=8787 ./scripts/dev.sh");
            exit(2)
        }),
        Err(_) => 8787,
    };
    let data = PathBuf::from(".data");
    let store = Store::open(&data, &PathBuf::from("fixtures/synthetic")).unwrap_or_else(|e| {
        eprintln!("Could not load local state ({e}). Run: ./scripts/dev.sh --reset");
        exit(1)
    });
    let mut store = store;
    loop {
        match store.work_one() {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => {
                eprintln!("Could not save local state ({e}). Run: ./scripts/dev.sh --reset");
                exit(1)
            }
        }
    }
    let http = tiny_http::Server::http(("127.0.0.1", port)).unwrap_or_else(|e| {
        eprintln!(
            "Could not listen on port {port} ({e}). Run: PORT={} ./scripts/dev.sh",
            port.saturating_add(1)
        );
        exit(1)
    });
    println!("Review desk ready (synthetic data only): http://127.0.0.1:{port}");
    server::serve(http, Arc::new(Mutex::new(store)));
}
