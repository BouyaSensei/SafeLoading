//! Pilotage de ComfyUI. Arret par PID du port, jamais par nom de process.

use crate::config::Config;
use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// PID qui ecoute sur le port (netstat -ano).
pub fn pid_on_port(port: u16) -> Option<u32> {
    let out = Command::new("netstat").args(["-ano", "-p", "TCP"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    for line in text.lines() {
        let c: Vec<&str> = line.split_whitespace().collect();
        if c.len() >= 5 && c[0] == "TCP" && c[1].ends_with(&format!(":{port}")) && c[3] == "LISTENING" {
            if let Ok(pid) = c[4].parse() {
                return Some(pid);
            }
        }
    }
    None
}

pub fn alive(url: &str) -> bool {
    ureq::get(&format!("{url}/system_stats"))
        .timeout(Duration::from_secs(3))
        .call()
        .is_ok()
}

pub fn device(url: &str) -> Option<String> {
    let resp = ureq::get(&format!("{url}/system_stats")).timeout(Duration::from_secs(5)).call().ok()?;
    let v: Value = serde_json::from_str(&resp.into_string().ok()?).ok()?;
    let arr = v.get("devices")?.as_array()?;
    let cuda = arr.iter().find(|d| d.get("type").and_then(Value::as_str) == Some("cuda"))?;
    Some(format!("cuda ({})", cuda.get("name").and_then(Value::as_str).unwrap_or("cuda")))
}


pub fn start(cfg: &Config) -> Result<u32, String> {
    if !cfg.comfy_exe.is_file() {
        return Err(format!("ComfyUI introuvable : {}", cfg.comfy_exe.display()));
    }
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&cfg.comfy_log)
        .map_err(|e| format!("journal inaccessible : {e}"))?;
    let err = log.try_clone().map_err(|e| format!("journal inaccessible : {e}"))?;
    let child = Command::new(&cfg.comfy_exe)
        .args(["main.py", "--listen", "127.0.0.1", "--port", &cfg.comfy_port.to_string()])
        .current_dir(&cfg.comfy_dir)
        .stdout(std::process::Stdio::from(log))
        .stderr(std::process::Stdio::from(err))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("demarrage impossible : {e}"))?;
    Ok(child.id())
}

pub fn wait_ready(url: &str, max_s: u64) -> Result<u64, String> {
    let t = Instant::now();
    let deadline = t + Duration::from_secs(max_s);
    while Instant::now() < deadline {
        if alive(url) {
            return Ok(t.elapsed().as_secs());
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err(format!("ComfyUI ne repond pas sous {max_s}s"))
}

/// Tue le PID qui ecoute sur le port. Ne touche a aucun autre processus.
pub fn stop(port: u16) -> Result<(), String> {
    match pid_on_port(port) {
        Some(pid) => {
            let out = Command::new("taskkill")
                .args(["/F", "/PID", &pid.to_string()])
                .output()
                .map_err(|e| e.to_string())?;
            if out.status.success() {
                Ok(())
            } else {
                Err(format!("taskkill {pid} echoue : {}", String::from_utf8_lossy(&out.stderr)))
            }
        }
        None => Ok(()),
    }
}
