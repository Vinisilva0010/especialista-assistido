use assisted_specialist::{evals, server, store::Store};
use std::{path::PathBuf, process::exit, sync::Arc, sync::Mutex};

/// Runs the cases recorded from human corrections. Exit code 1 blocks a release.
fn run_evals() {
    let cases = evals::load(&PathBuf::from(".data/evals.jsonl")).unwrap_or_else(|e| {
        eprintln!("Could not read eval cases ({e}). Run: ./scripts/dev.sh --reset");
        exit(1)
    });
    let failed: Vec<_> = cases.iter().filter(|c| !c.passes()).collect();
    for c in &failed {
        println!("FAIL {} (shown as checked, human refused it)", c.id);
    }
    let false_ok = cases.iter().filter(|c| c.was_false_ok()).count();
    println!(
        "{} eval cases, {} failing, {false_ok} false OK at review time",
        cases.len(),
        failed.len()
    );
    if !failed.is_empty() {
        exit(1)
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("evals") {
        return run_evals();
    }
    let port: u16 = match std::env::var("PORT") {
        Ok(p) => p.parse().unwrap_or_else(|_| {
            eprintln!("PORT must be a number. Run: PORT=8787 ./scripts/dev.sh");
            exit(2)
        }),
        Err(_) => 8787,
    };
    let data = PathBuf::from(".data");
    let store = Store::open(&data, &PathBuf::from("fixtures/synthetic")).unwrap_or_else(|e| {
        eprintln!(
            "Could not load local state ({:?}). To delete the local demo state run: ./scripts/dev.sh --reset",
            e.kind()
        );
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
    server::serve(http, Arc::new(Mutex::new(store)), port);
}
