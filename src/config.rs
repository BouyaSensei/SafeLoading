use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub daemon_port: u16,
    pub strata_url: String,
    pub basalt_url: String,
    pub basalt_api_key: Option<String>,
    pub basalt_model: Option<String>,
    pub comfy_url: String,
    pub comfy_port: u16,
    pub comfy_dir: PathBuf,
    pub comfy_exe: PathBuf,
    pub comfy_log: PathBuf,
    pub state_file: PathBuf,
    pub serve_log: PathBuf,
    pub model_fallback: String,
    pub min_free_vram_mib: u64,
    pub min_free_ram_mib: u64,
    pub queue_wait_s: u64,
    pub comfy_start_s: u64,
    pub strata_load_s: u64,
    pub basalt_load_s: u64,
}

impl Default for Config {
    fn default() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        Config {
            daemon_port: 8765,
            strata_url: "http://127.0.0.1:8090".into(),
            basalt_url: "http://127.0.0.1:8080".into(),
            basalt_api_key: None,
            basalt_model: None,
            comfy_url: "http://127.0.0.1:8188".into(),
            comfy_port: 8188,
            comfy_dir: PathBuf::from(r"C:\Users\ax_95\Documents\ComfyUI"),
            comfy_exe: PathBuf::from(r"C:\Users\ax_95\Documents\ComfyUI\.venv\Scripts\python.exe"),
            comfy_log: PathBuf::from(r"E:\REA\comfy.log"),
            state_file: exe_dir.join("state.json"),
            serve_log: exe_dir.join("serve.log"),
            // Secours seulement : le nom reel est relu a chaque chargement.
            model_fallback: "swift-iq2_xs".into(),
            min_free_vram_mib: 8000,
            min_free_ram_mib: 3000,
            queue_wait_s: 180,
            comfy_start_s: 240,
            strata_load_s: 420,
            basalt_load_s: 420,
        }
    }
}

impl Config {
    pub fn daemon_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.daemon_port)
    }

    pub fn load() -> Config {
        let mut cfg = Config::default();
        if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())) {
            for name in ["safeload.json", "config.json"] {
                let path = dir.join(name);
                if path.is_file() {
                    if let Ok(text) = std::fs::read_to_string(&path) {
                        apply_file(&mut cfg, &text);
                    }
                    break;
                }
            }
        }
        if let Ok(v) = std::env::var("SAFELOAD_PORT") {
            if let Ok(p) = v.parse() {
                cfg.daemon_port = p;
            }
        }
        if let Ok(v) = std::env::var("STRATA_APP_URL") {
            cfg.strata_url = v;
        }
        if let Ok(v) = std::env::var("BASALT_URL") {
            cfg.basalt_url = v;
        }
        if let Ok(v) = std::env::var("BASALT_API_KEY").or_else(|_| std::env::var("STRATA_API_KEY")) {
            cfg.basalt_api_key = Some(v);
        }
        if let Ok(v) = std::env::var("BASALT_MODEL") {
            cfg.basalt_model = Some(v);
        }
        if let Ok(v) = std::env::var("BASALT_LOAD_S") {
            if let Ok(n) = v.parse() {
                cfg.basalt_load_s = n;
            }
        }
        if let Ok(v) = std::env::var("COMFY_URL") {
            cfg.comfy_url = v;
        }
        cfg
    }
}

fn apply_file(cfg: &mut Config, text: &str) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    let u = |k: &str| v.get(k).and_then(Value::as_u64);
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(String::from);
    if let Some(p) = u("daemon_port") {
        cfg.daemon_port = p as u16;
    }
    if let Some(p) = u("comfy_port") {
        cfg.comfy_port = p as u16;
    }
    if let Some(x) = s("strata_url") {
        cfg.strata_url = x;
    }
    if let Some(x) = s("basalt_url") {
        cfg.basalt_url = x;
    }
    if let Some(x) = s("basalt_api_key") {
        cfg.basalt_api_key = Some(x);
    }
    if let Some(x) = s("basalt_model") {
        cfg.basalt_model = Some(x);
    }
    if let Some(x) = s("comfy_url") {
        cfg.comfy_url = x;
    }
    if let Some(x) = s("comfy_dir") {
        cfg.comfy_dir = PathBuf::from(x);
    }
    if let Some(x) = s("comfy_exe") {
        cfg.comfy_exe = PathBuf::from(x);
    }
    if let Some(x) = s("comfy_log") {
        cfg.comfy_log = PathBuf::from(x);
    }
    if let Some(x) = s("serve_log") {
        cfg.serve_log = PathBuf::from(x);
    }
    if let Some(x) = s("model_fallback") {
        cfg.model_fallback = x;
    }
    for (key, field) in [
        ("min_free_vram_mib", &mut cfg.min_free_vram_mib),
        ("min_free_ram_mib", &mut cfg.min_free_ram_mib),
        ("queue_wait_s", &mut cfg.queue_wait_s),
        ("comfy_start_s", &mut cfg.comfy_start_s),
        ("strata_load_s", &mut cfg.strata_load_s),
        ("basalt_load_s", &mut cfg.basalt_load_s),
    ] {
        if let Some(n) = u(key) {
            *field = n;
        }
    }
}

use serde_json::Value;
