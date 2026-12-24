//! Loopback-only HTTP server for the review desk.

use crate::store::Store;
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Request, Response, Server};

pub fn serve(server: Server, store: Arc<Mutex<Store>>) {
    for request in server.incoming_requests() {
        handle(request, &store);
    }
}

fn handle(request: Request, store: &Mutex<Store>) {
    let (status, kind, body) = match (request.method(), request.url()) {
        (Method::Get, "/api/tasks") => {
            let store = store.lock().unwrap_or_else(|e| e.into_inner());
            (
                200,
                "application/json",
                serde_json::to_string(&store.tasks).unwrap_or_default(),
            )
        }
        _ => (404, "text/plain", "not found".to_string()),
    };
    let header = Header::from_bytes("Content-Type", kind).expect("static header");
    let _ = request.respond(
        Response::from_string(body)
            .with_status_code(status)
            .with_header(header),
    );
}
