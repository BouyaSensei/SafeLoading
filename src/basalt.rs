//! Pilotage de Basalt par son API locale.
//! Le modèle n'est jamais devine : on lit celui que Basalt sert ou deklaré.

use crate::config::Config;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

fn parse_body(response: ureq::Response) -> Result<Value, String> {
    let text = response.into_string().map_err(|e| format!("reponse illisible : {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("JSON Basalt illisible : {e}"))
}

fn get_json(cfg: &Config, path: &str, timeout_s: u64) -> Result<Value, String> {
    let url = format!("{}{}", cfg.basalt_url, path);
    let mut req = ureq::get(&url).timeout(Duration::from_secs(timeout_s));
    if let Some(key) = cfg.basalt_api_key.as_deref() {
        req = req.set("Authorization", &format!("Bearer {key}"));
    }
    match req.call() {
        Ok(response) => parse_body(response),
        Err(ureq::Error::Status(code, response)) => {
            let text = response.into_string().unwrap_or_default();
            Err(format!("GET {url} : HTTP {code} — {text}"))
        }
        Err(e) => Err(format!("GET {url} : {e}")),
    }
}

fn post_json(cfg: &Config, path: &str, body: Value, timeout_s: u64) -> Result<Value, String> {
    let url = format!("{}{}", cfg.basalt_url, path);
    let mut req = ureq::post(&url)
        .timeout(Duration::from_secs(timeout_s))
        .set("Content-Type", "application/json");
    if let Some(key) = cfg.basalt_api_key.as_deref() {
        req = req.set("Authorization", &format!("Bearer {key}"));
    }
    match req.send_string(&body.to_string()) {
        Ok(response) => parse_body(response),
        Err(ureq::Error::Status(code, response)) => {
            let text = response.into_string().unwrap_or_default();
            Err(format!("POST {url} : HTTP {code} — {text}"))
        }
        Err(e) => Err(format!("POST {url} : {e}")),
    }
}

pub fn status(cfg: &Config) -> Result<Value, String> {
    get_json(cfg, "/v1/status", 10)
}

fn models(cfg: &Config) -> Result<Value, String> {
    get_json(cfg, "/v1/models", 10)
}

fn in_flight(st: &Value) -> u64 {
    st.pointer("/activity/in_flight")
        .and_then(Value::as_u64)
        .or_else(|| st.get("in_flight").and_then(Value::as_u64))
        .unwrap_or(0)
}

/// Modèle actuellement servi, seulement s'il est vraiment charge et pas en cours de chargement.
pub fn loaded_model(cfg: &Config) -> Option<String> {
    let st = status(cfg).ok()?;
    if st.get("loaded").and_then(Value::as_bool) != Some(true)
        || st.get("loading").and_then(Value::as_bool) == Some(true)
    {
        return None;
    }
    if let Some(model) = st.get("model").and_then(Value::as_str) {
        return Some(model.to_string());
    }
    let v = models(cfg).ok()?;
    v.get("data")?.as_array()?.iter().find_map(|m| {
        let loaded = m.pointer("/status/value").and_then(Value::as_str) == Some("loaded")
            || m.get("status").and_then(Value::as_str) == Some("loaded");
        if loaded {
            m.get("id").and_then(Value::as_str).map(String::from)
        } else {
            None
        }
    })
}

/// Model a charger : configuration facultative, puis modele courant, puis premier modele declare.
pub fn desired_model(cfg: &Config) -> Option<String> {
    if let Some(model) = cfg.basalt_model.as_deref() {
        return Some(model.to_string());
    }
    if let Ok(st) = status(cfg) {
        if let Some(model) = st.get("model").and_then(Value::as_str) {
            return Some(model.to_string());
        }
    }
    let v = models(cfg).ok()?;
    v.get("data")?.as_array()?.iter().find_map(|m| {
        m.get("id").and_then(Value::as_str).map(String::from)
    })
}

/// Attend la fin des requetes et d'un chargement eventuel.
pub fn wait_queue_empty(cfg: &Config, max_s: u64) -> Result<u64, String> {
    let start = Instant::now();
    let deadline = start + Duration::from_secs(max_s);
    loop {
        let st = status(cfg)?;
        let waiting = in_flight(&st);
        let loading = st.get("loading").and_then(Value::as_bool) == Some(true);
        if waiting == 0 && !loading {
            return Ok(start.elapsed().as_secs());
        }
        if Instant::now() >= deadline {
            return Err(format!("Basalt encore occupe ({waiting} requete(s), chargement={loading})"));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Decharge un modele. Le statut de la reponse compte, pas seulement le HTTP 200.
pub fn unload(cfg: &Config, model: Option<&str>) -> Result<String, String> {
    let body = model.map(|m| json!({"model": m})).unwrap_or_else(|| json!({}));
    let v = post_json(cfg, "/v1/unload", body, 120)?;
    let result = v.get("status").and_then(Value::as_str).unwrap_or("");
    match result {
        "unloaded" | "not loaded" => Ok(result.to_string()),
        "busy" => Err("Basalt refuse le dechargement : requete ou chargement en cours".into()),
        "unsupported" => Err("Basalt ne supporte pas le dechargement de ce moteur".into()),
        _ if v.get("loaded").and_then(Value::as_bool) == Some(false) => Ok("unloaded".into()),
        _ => Err(format!("dechargement Basalt inattendu : {}", v)),
    }
}

/// Charge le modele demande et attend qu'il soit reellement servi.
pub fn load(cfg: &Config, model: Option<&str>, max_s: u64) -> Result<Value, String> {
    let desired = model.map(String::from).or_else(|| desired_model(cfg));
    if let (Some(wanted), Ok(st)) = (desired.as_deref(), status(cfg)) {
        let current = st.get("model").and_then(Value::as_str);
        if st.get("loaded").and_then(Value::as_bool) == Some(true)
            && st.get("loading").and_then(Value::as_bool) != Some(true)
            && (desired.is_none() || current == Some(wanted))
        {
            return Ok(st);
        }
    }
    let body = desired.as_deref().map(|m| json!({"model": m})).unwrap_or_else(|| json!({}));
    post_json(cfg, "/v1/load", body, max_s + 60)?;
    let deadline = Instant::now() + Duration::from_secs(max_s);
    loop {
        if let Ok(st) = status(cfg) {
            let current = st.get("model").and_then(Value::as_str);
            if st.get("loaded").and_then(Value::as_bool) == Some(true)
                && st.get("loading").and_then(Value::as_bool) != Some(true)
                && desired.as_deref().map(|m| current == Some(m)).unwrap_or(true)
            {
                return Ok(st);
            }
        }
        if Instant::now() >= deadline {
            let name = desired.unwrap_or_else(|| "modèle déclaré".into());
            return Err(format!("Basalt n'a pas chargé {name} sous {max_s}s"));
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// Résumé stable pour l'interface : pas de clé API dans la reponse.
pub fn summarize(cfg: &Config) -> Value {
    match status(cfg) {
        Ok(st) => json!({
            "reachable": true,
            "loaded": st.get("loaded").and_then(Value::as_bool).unwrap_or(false),
            "loading": st.get("loading").and_then(Value::as_bool).unwrap_or(false),
            "model": st.get("model").and_then(Value::as_str),
            "in_flight": in_flight(&st),
            "engine": st.get("engine").and_then(Value::as_str),
            "context": st.get("context"),
            "status": st,
        }),
        Err(e) => json!({"reachable": false, "error": e}),
    }
}
