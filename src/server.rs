//! Serveur HTTP : API JSON pour les scripts, page HTML pour l'humain.
//! Le meme port porte les deux ; l'interface se met a jour en interrogant /api/state.

use crate::state;
use crate::{basalt, comfy, config::Config, daemon, ops, strata, sys, web};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;

pub fn handle(mut stream: TcpStream, cfg: &Config) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    loop {
        let n = stream.read(&mut tmp)?;
        if n == 0 { break; }
        buf.extend_from_slice(&tmp[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") { break; }
        if buf.len() > 65536 { break; }
    }
    let head = String::from_utf8_lossy(&buf).to_string();
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let len: usize = lines.find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.eq_ignore_ascii_case("content-length").then(|| v.trim().parse().ok())?
    }).unwrap_or(0);
    let body_start = buf.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4).unwrap_or(buf.len());
    let body: Value = if len > 0 {
        serde_json::from_str(&String::from_utf8_lossy(&buf[body_start.min(buf.len())..])).unwrap_or(Value::Null)
    } else { Value::Null };

    let clean = path.split('?').next().unwrap_or(&path).to_string();
    let (code, ctype, payload) = route(&method, &clean, body, cfg);
    let text = if ctype == "text/html" {
        payload.as_str().unwrap_or_default().to_string()
    } else {
        serde_json::to_string_pretty(&payload).unwrap_or_default()
    };
    let resp = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{text}",
        text.len(),
        reason = if code < 400 { "OK" } else { "Error" }
    );
    stream.write_all(resp.as_bytes())?;
    stream.flush()
}

fn route(method: &str, path: &str, _body: Value, cfg: &Config) -> (u16, &'static str, Value) {
    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => (200, "text/html", json!(web::PAGE)),
        ("GET", "/api/state") => (200, "application/json", full_state(cfg)),
        ("POST", "/api/acquire") => {
            let v = ops::acquire(cfg);
            (if v["ok"].as_bool().unwrap_or(false) { 200 } else { 500 }, "application/json", v)
        }
        ("POST", "/api/release") => {
            let v = ops::release(cfg);
            (if v["ok"].as_bool().unwrap_or(false) { 200 } else { 500 }, "application/json", v)
        }
        ("POST", "/api/basalt/hotload") => {
            let v = ops::hotload_basalt(cfg);
            (if v["ok"].as_bool().unwrap_or(false) { 200 } else { 500 }, "application/json", v)
        }
        ("POST", "/api/panic") => {
            let v = ops::panic_stop(cfg);
            (if v["ok"].as_bool().unwrap_or(false) { 200 } else { 500 }, "application/json", v)
        }
        ("POST", "/api/stop") => {
            state::store().event("daemon_stop", "arrêt demandé depuis l'interface");
            daemon::request_stop(cfg);
            (200, "application/json", json!({ "ok": true, "msg": "arrêt en cours" }))
        }
        _ => (404, "application/json", json!({ "ok": false, "error": "route inconnue" })),
    }
}

/// Tout ce que l'interface affiche : etat, mesures, et les trois moteurs.
pub fn full_state(cfg: &Config) -> Value {
    let snap = state::store().snapshot();
    let strata_state = strata::summarize(&cfg.strata_url);
    let basalt_state = basalt::summarize(cfg);
    let alive = comfy::alive(&cfg.comfy_url);
    json!({
        "phase": snap.phase_key,
        "phase_label": snap.phase_label,
        "code": snap.code,
        "lights": { "strata": snap.strata_light, "comfyui": snap.comfy_light, "basalt": snap.basalt_light },
        "since": snap.since,
        "model": snap.model,
        "basalt_model": snap.basalt_model,
        "return_provider": snap.return_provider,
        "last_error": snap.last_error,
        "run": snap.run,
        "history": snap.history,
        "events": snap.events,
        "gpu": sys::gpu(),
        "ram": sys::ram(),
        "strata": { "url": cfg.strata_url, "state": strata_state },
        "basalt": { "url": cfg.basalt_url, "state": basalt_state },
        "comfyui": { "url": cfg.comfy_url, "alive": alive,
                     "device": alive.then(|| comfy::device(&cfg.comfy_url)).flatten(),
                     "pid": snap.comfy_pid },
        "busy": ops::BUSY.load(std::sync::atomic::Ordering::SeqCst),
    })
}
