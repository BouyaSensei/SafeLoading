//! SafeLoad — partage la GPU entre Strata, Basalt et ComfyUI.
//! Interface : http://127.0.0.1:8765/

mod basalt;
mod comfy;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
mod config;
mod daemon;
mod ops;
mod server;
mod state;
mod strata;
mod sys;
mod web;

use config::Config;
use serde_json::Value;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.get(0).map(String::as_str).unwrap_or("serve");
    let cfg = Config::load();

    match cmd {
        "serve" => std::process::exit(daemon::serve()),
        "--daemon" => std::process::exit(daemon::serve_daemon()),
        "acquire" => api("POST", "/api/acquire", &cfg),
        "release" => api("POST", "/api/release", &cfg),
        "hotload" => api("POST", "/api/basalt/hotload", &cfg),
        "stop" => api("POST", "/api/stop", &cfg),
        "status" => status(&cfg),
        "open" => open_browser(&cfg),
        "url" => println!("http://127.0.0.1:{}/", cfg.daemon_port),
        other => {
            eprintln!("commande inconnue : {other}");
            eprintln!("usage : safeload serve|acquire|release|hotload|status|stop|open|url");
            std::process::exit(2);
        }
    }
}

fn api(method: &str, path: &str, cfg: &Config) {
    let url = format!("{}{path}", cfg.daemon_url());
    let resp = match method {
        "POST" => ureq::post(&url).timeout(Duration::from_secs(cfg.strata_load_s.max(cfg.basalt_load_s) + 120)).call(),
        _ => ureq::get(&url).timeout(Duration::from_secs(30)).call(),
    };
    match resp {
        Ok(r) => {
            let text = r.into_string().unwrap_or_default();
            print_pretty(&text);
        }
        Err(e) => {
            eprintln!("le démon ne répond pas sur {}: {e}", url);
            eprintln!("démarre-le : safeload serve");
            std::process::exit(1);
        }
    }
}

fn status(cfg: &Config) {
    let url = cfg.daemon_url();
    match ureq::get(&format!("{url}/api/state")).timeout(Duration::from_secs(20)).call() {
        Ok(r) => {
            let text = r.into_string().unwrap_or_default();
            print_pretty(&text);
        }
        Err(e) => {
            eprintln!("démon inaccessible : {e}");
            std::process::exit(1);
        }
    }
}

fn open_browser(cfg: &Config) {
    let url = format!("http://127.0.0.1:{}/", cfg.daemon_port);
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", &url])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn();
    println!("interface : {url}");
}

/// Rendum lisible : les etapes en premiere, puis les mesures, puis le journal.
fn print_pretty(text: &str) {
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    if let Some(run) = v.get("run") {
        println!("Séquence {} en cours", run["kind"].as_str().unwrap_or("?"));
        for s in run["steps"].as_array().unwrap_or(&vec![]).iter() {
            let mark = match s["state"].as_str().unwrap_or("") {
                "Done" => "✓", "Failed" => "✕", "Running" => "»", "Skipped" => "—", _ => "·",
            };
            let detail = s["detail"].as_str().unwrap_or("");
            println!("  {mark} {}{}", s["label"].as_str().unwrap_or(""),
                if detail.is_empty() { String::new() } else { format!(" — {detail}") });
        }
    }
    if let Some(code) = v.get("code").and_then(Value::as_u64) {
        println!("\nCode {code} · {}", v["phase_label"].as_str().unwrap_or(""));
    }
    if let Some(e) = v.get("last_error").and_then(Value::as_str) {
        println!("Erreur : {e}");
    }
    println!("{}", text);
}
