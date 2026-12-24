//! Loopback-only HTTP server for the review desk.

use crate::account::account;
use crate::evals;
use crate::review::{self, Action};
use crate::store::{Store, Task, TaskState};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tiny_http::{Header, Method, Request, Response, Server};

const MAX_BODY: u64 = 4096;
const INDEX: &str = include_str!("../web/index.html");
const CSS: &str = include_str!("../web/app.css");
const JS: &str = include_str!("../web/app.js");

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Body {
    field: String,
    value: String,
    reason: String,
    signer: String,
    role: String,
    accept: bool,
}

struct Reply {
    status: u16,
    kind: &'static str,
    body: String,
}

fn reply(status: u16, kind: &'static str, body: impl Into<String>) -> Reply {
    Reply {
        status,
        kind,
        body: body.into(),
    }
}

fn data(value: Value) -> Reply {
    reply(200, "application/json", value.to_string())
}

fn fail(status: u16, message: &str) -> Reply {
    reply(
        status,
        "application/json",
        json!({ "error": message }).to_string(),
    )
}

pub fn serve(server: Server, store: Arc<Mutex<Store>>, port: u16) {
    for request in server.incoming_requests() {
        let store = Arc::clone(&store);
        std::thread::spawn(move || handle(request, &store, port));
    }
}

fn handle(mut request: Request, store: &Mutex<Store>, port: u16) {
    let out = route(&mut request, store, port);
    let mut response = Response::from_string(out.body).with_status_code(out.status);
    for (name, value) in [
        ("Content-Type", out.kind),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
        (
            "Content-Security-Policy",
            "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
    ] {
        if let Ok(header) = Header::from_bytes(name, value) {
            response.add_header(header);
        }
    }
    let _ = request.respond(response);
}

fn header<'a>(request: &'a Request, name: &'static str) -> Option<&'a str> {
    request
        .headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str())
}

fn route(request: &mut Request, store: &Mutex<Store>, port: u16) -> Reply {
    // Refuses other host names (DNS rebinding) even though we bind loopback.
    let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    if !header(request, "Host").is_some_and(|h| hosts.iter().any(|x| x == h)) {
        return fail(403, "Unknown host.");
    }
    let url = request.url().to_string();
    let method = request.method().clone();
    match (&method, url.as_str()) {
        (Method::Get, "/") => return reply(200, "text/html; charset=utf-8", INDEX),
        (Method::Get, "/app.css") => return reply(200, "text/css; charset=utf-8", CSS),
        (Method::Get, "/app.js") => return reply(200, "text/javascript; charset=utf-8", JS),
        (Method::Get, "/favicon.ico") => return reply(204, "image/x-icon", ""),
        _ => {}
    }
    let Some(path) = url.strip_prefix("/api/tasks") else {
        return fail(404, "Not found.");
    };
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let body = if method == Method::Post {
        // A custom header cannot be sent cross-origin without a preflight.
        if header(request, "X-Review-Desk") != Some("1") {
            return fail(403, "Request did not come from the review desk.");
        }
        let mut raw = String::new();
        if request
            .as_reader()
            .take(MAX_BODY + 1)
            .read_to_string(&mut raw)
            .is_err()
            || raw.len() as u64 > MAX_BODY
        {
            return fail(413, "Request body is too large or unreadable.");
        }
        match serde_json::from_str::<Body>(&raw) {
            Ok(b) => b,
            Err(_) => return fail(400, "Invalid request body."),
        }
    } else {
        Body::default()
    };
    let mut store = store.lock().unwrap_or_else(|e| e.into_inner());
    match (&method, parts.as_slice()) {
        (Method::Get, []) => data(json!(store.tasks.iter().map(view).collect::<Vec<_>>())),
        (Method::Get, [id, "export"]) => match store.task_mut(id) {
            Some(task) => match review::export(task) {
                Ok(v) => data(v),
                Err(e) => fail(409, &e),
            },
            None => fail(404, "Unknown task."),
        },
        (Method::Post, [id, action]) => post(&mut store, id, action, &body),
        _ => fail(404, "Not found."),
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn view(task: &Task) -> Value {
    let fields = task
        .preparation
        .as_ref()
        .map(|p| review::effective(p, &task.review));
    json!({
        "id": task.meta.id,
        "title": task.meta.title,
        "deadline": task.meta.deadline,
        "responsible": task.meta.responsible,
        "state": task.state,
        "docs": task.docs,
        "fields": fields,
        "flags": task.preparation.as_ref().map(|p| &p.flags),
        "signature": task.review.signature,
        "rejection": task.review.rejection,
        "account": account(task),
    })
}

fn post(store: &mut Store, id: &str, action: &str, body: &Body) -> Reply {
    let evals_path = store.data_dir.join("evals.jsonl");
    let Some(task) = store.task_mut(id) else {
        return fail(404, "Unknown task.");
    };
    let before = task.clone();
    let now = now();
    let result = match action {
        "open" => Ok(()),
        "approve" => review::decide(task, &body.field, Action::Approve, "", &body.reason, now),
        "correct" => review::decide(
            task,
            &body.field,
            Action::Correct,
            &body.value,
            &body.reason,
            now,
        ),
        "reject-field" => review::decide(task, &body.field, Action::Reject, "", &body.reason, now),
        "undo" => review::undo(task, &body.field),
        "approve-checked" => review::approve_checked(task, now).map(|_| ()),
        "sign" => review::sign(task, &body.signer, &body.role, body.accept, now),
        "reject" => review::reject_task(task, &body.signer, &body.role, &body.reason, now),
        _ => return fail(404, "Unknown action."),
    };
    if let Err(e) = result {
        *task = before;
        return fail(409, &e);
    }
    if before.state == TaskState::Prepared {
        task.review.touch(now, action == "open");
    }
    let task_view = view(task);
    let finished = matches!(action, "sign" | "reject").then(|| evals::cases(task));
    // Cases first: if they cannot be written, the decision is not saved either.
    let saved = match &finished {
        Some(cases) => evals::upsert(&evals_path, cases),
        None => Ok(()),
    }
    .and_then(|()| store.save());
    match saved {
        Ok(()) => {
            eprintln!("task {id}: {action}");
            data(task_view)
        }
        Err(_) => {
            if let Some(task) = store.task_mut(id) {
                *task = before;
            }
            fail(
                500,
                "Could not save. Check disk space and permissions of the .data folder, then retry.",
            )
        }
    }
}
