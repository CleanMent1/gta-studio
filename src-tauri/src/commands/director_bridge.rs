//! Localhost HTTP/1.1 bridge (`127.0.0.1:47892`) allowing `gta-studio-mcp` to drive
//! the live 3D Modo Diretor inside the Tauri desktop app (load scenes, patch actors/cameras,
//! capture multimodal PNG frames for AI visual self-review, and record 60fps WebM takes).

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

const BRIDGE_BIND_ADDR: &str = "127.0.0.1:47892";

static NEXT_REQ_ID: AtomicU64 = AtomicU64::new(1);
static PENDING: OnceLock<Mutex<HashMap<u64, mpsc::Sender<Value>>>> = OnceLock::new();

fn pending_map() -> &'static Mutex<HashMap<u64, mpsc::Sender<Value>>> {
    PENDING.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Start the localhost Director Bridge server in a detached background thread.
pub fn start_director_bridge(app: AppHandle) {
    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind(BRIDGE_BIND_ADDR) else {
            return;
        };
        for stream in listener.incoming().flatten() {
            let app_clone = app.clone();
            std::thread::spawn(move || handle_client(stream, app_clone));
        }
    });
}

fn write_http_json(stream: &mut TcpStream, status: &str, body: &Value) {
    let bytes = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.write_all(&bytes);
}

fn read_http_body(stream: &mut TcpStream) -> Option<(String, Vec<u8>)> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let mut header_end = None;
    let mut content_len = 0usize;

    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if header_end.is_none() {
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = Some(pos + 4);
                        let hdr_str = String::from_utf8_lossy(&buf[..pos]);
                        for line in hdr_str.lines() {
                            if let Some(rest) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                                content_len = rest.trim().parse::<usize>().unwrap_or(0);
                            }
                        }
                    }
                }
                if let Some(he) = header_end {
                    if buf.len() >= he + content_len {
                        let first_line = String::from_utf8_lossy(&buf[..he])
                            .lines()
                            .next()
                            .unwrap_or("")
                            .to_string();
                        let body = buf[he..he + content_len].to_vec();
                        return Some((first_line, body));
                    }
                }
            }
            Err(_) => break,
        }
    }
    None
}

fn handle_client(mut stream: TcpStream, app: AppHandle) {
    let Some((first_line, body)) = read_http_body(&mut stream) else {
        write_http_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": "Invalid HTTP request" }));
        return;
    };

    if first_line.starts_with("GET /health") {
        write_http_json(&mut stream, "200 OK", &json!({ "ok": true, "bridge": "gta-studio-director" }));
        return;
    }

    let parsed: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => {
            write_http_json(&mut stream, "400 Bad Request", &json!({ "ok": false, "error": format!("JSON inválido: {e}") }));
            return;
        }
    };

    let command = parsed
        .get("command")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let payload = parsed.get("payload").cloned().unwrap_or_else(|| json!({}));

    let req_id = NEXT_REQ_ID.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = mpsc::channel::<Value>();
    if let Ok(mut guard) = pending_map().lock() {
        guard.insert(req_id, tx);
    }

    if let Err(e) = app.emit(
        "director-bridge-request",
        json!({
            "id": req_id,
            "command": command,
            "payload": payload
        }),
    ) {
        if let Ok(mut guard) = pending_map().lock() {
            guard.remove(&req_id);
        }
        write_http_json(&mut stream, "500 Internal Server Error", &json!({ "ok": false, "error": format!("Falha ao emitir evento Tauri: {e}") }));
        return;
    }

    let wait_secs = if command == "record_take" { 720 } else { 60 };
    match rx.recv_timeout(Duration::from_secs(wait_secs)) {
        Ok(reply) => write_http_json(&mut stream, "200 OK", &reply),
        Err(_) => {
            if let Ok(mut guard) = pending_map().lock() {
                guard.remove(&req_id);
            }
            write_http_json(
                &mut stream,
                "504 Gateway Timeout",
                &json!({ "ok": false, "error": format!("Timeout aguardando o Modo Diretor responder ao comando '{command}'.") }),
            );
        }
    }
}

/// Called by the React frontend (`DirectorModeView`) to deliver the response back to `gta-studio-mcp`.
#[tauri::command]
pub fn director_bridge_reply(
    id: u64,
    ok: bool,
    data: Option<Value>,
    error: Option<String>,
) -> Result<(), String> {
    let sender = pending_map()
        .lock()
        .map_err(|e| e.to_string())?
        .remove(&id);
    if let Some(tx) = sender {
        let _ = tx.send(json!({
            "ok": ok,
            "data": data.unwrap_or(Value::Null),
            "error": error
        }));
    }
    Ok(())
}
