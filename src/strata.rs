//! Pilotage de l'application Strata par son API locale.
//! L'id et le port d'instance changent a chaque chargement : jamais les graver.

use serde_json::{json, Value};
use std::time::{Duration, Instant};

fn get_json(url: &str, timeout_s: u64) -> Result<Value, String> {
    let resp = ureq::get(url).timeout(Duration::from_secs(timeout_s)).call()
        .map_err(|e| format!("GET {url} : {e}"))?;
    serde_json::from_str(&resp.into_string().map_err(|e| e.to_string())?)
        .map_err(|e| format!("reponse illisible : {e}"))
}

fn post_json(url: &str, body: Value, timeout_s: u64) -> Result<Value, String> {
    let resp = ureq::post(url)
        .timeout(Duration::from_secs(timeout_s))
        .set("Content-Type", "application/json")
        .send_string(&body.to_string())
        .map_err(|e| format!("POST {url} : {e}"))?;
    Ok(serde_json::from_str(&resp.into_string().unwrap_or_default()).unwrap_or(Value::Null))
}

pub fn ready_instance(url: &str) -> Result<Option<Value>, String> {
    let st = get_json(&format!("{url}/api/native"), 10)?;
    Ok(st.get("instances").and_then(Value::as_array).and_then(|l| {
        l.iter().find(|i| i.get("status").and_then(Value::as_str) == Some("ready")).cloned()
    }))
}

/// Requêtes encore actives : l'app refuse un dechargement pendant une requête.
pub fn active_requests(url: &str) -> Result<Vec<Value>, String> {
    let st = get_json(&format!("{url}/api/serving"), 10)?;
    Ok(st.get("requests").and_then(Value::as_array).map(|l| {
        l.iter().filter(|r| matches!(r.get("state").and_then(Value::as_str),
            Some("queued") | Some("generating") | Some("running")))
            .cloned().collect::<Vec<_>>()
    }).unwrap_or_default())
}

pub fn wait_queue_empty(url: &str, max_s: u64) -> Result<Vec<Value>, String> {
    let deadline = Instant::now() + Duration::from_secs(max_s);
    loop {
        let active = active_requests(url)?;
        if active.is_empty() || Instant::now() >= deadline {
            return Ok(active);
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

pub fn unload(url: &str, instance_id: &str) -> Result<(), String> {
    post_json(&format!("{url}/api/native/instances/{instance_id}/unload"), json!({}), 60)?;
    Ok(())
}

/// Rechargement par l'API de l'application : decharger = arreter le moteur,
/// recharger = un demarrage complet. On suit jusqu'a ready.
pub fn load(url: &str, model: &str, max_s: u64) -> Result<Value, String> {
    if let Ok(Some(ins)) = ready_instance(url) {
        if ins.get("model").and_then(Value::as_str) == Some(model) {
            return Ok(ins);
        }
    }
    let _ = post_json(&format!("{url}/api/native/operations"),
        json!({"kind": "load", "args": {"model": model}}), 60)?;
    let deadline = Instant::now() + Duration::from_secs(max_s);
    loop {
        std::thread::sleep(Duration::from_secs(3));
        if let Ok(Some(ins)) = ready_instance(url) {
            if ins.get("model").and_then(Value::as_str) == Some(model) {
                return Ok(ins);
            }
        }
        if Instant::now() >= deadline {
            return Err(format!("Strata n'est pas revenue prete sous {max_s}s (modele {model})"));
        }
    }
}

pub fn summarize(url: &str) -> Value {
    match get_json(&format!("{url}/api/native"), 8) {
        Ok(st) => {
            let instances = st.get("instances").and_then(Value::as_array).map(|l| {
                l.iter().map(|i| json!({
                    "id": i.get("id"), "model": i.get("model"), "port": i.get("port"),
                    "status": i.get("status"), "phase": i.get("phase"),
                })).collect::<Vec<_>>()
            }).unwrap_or_default();
            json!({"reachable": true, "instances": instances})
        }
        Err(e) => json!({"reachable": false, "error": e}),
    }
}
