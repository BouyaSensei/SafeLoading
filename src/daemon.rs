//! Demon : HTTP, surveillant, reconcile. `serve` est son superviseur.

use crate::config::Config;
use crate::state::{self, Phase};
use crate::{comfy, ops, server, strata, sys};
use std::io::Write;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

const DETACHED: u32 = 0x0000_0008 | 0x0200_0000 | 0x0100_0000;
const NO_WINDOW: u32 = 0x0800_0000; // CREATE_NO_WINDOW

fn stop_flag(cfg: &Config) -> PathBuf {
    cfg.state_file.with_extension("stop")
}

pub fn request_stop(cfg: &Config) {
    let _ = std::fs::write(stop_flag(cfg), b"stop");
}

/// (annee, mois, jour, heure, minute, seconde) — algorithme de Hinnant.
pub fn civil(ts: u64) -> (u64, u64, u64, u64, u64, u64) {
    let days = ts / 86400;
    let rem = ts % 86400;
    let z = days + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
}

pub fn stamp() -> String {
    let (y, mo, d, h, mi, s) = civil(state::now());
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}

static LOGFILE: OnceLock<PathBuf> = OnceLock::new();

pub fn log(msg: &str) {
    let line = format!("{} {}", stamp(), msg);
    eprintln!("{line}");
    if let Some(p) = LOGFILE.get() {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// Superviseur : tient le demon vivant, survit a la fermeture de la session.
pub fn serve() -> i32 {
    let cfg = Config::load();
    panic_hook();
    let _ = LOGFILE.set(cfg.serve_log.clone());
    let flag = stop_flag(&cfg);
    let _ = std::fs::remove_file(&flag);
    log("superviseur démarré");

    let mut restarts = 0u32;
    loop {
        if flag.exists() {
            let _ = std::fs::remove_file(&flag);
            return 0;
        }
        match spawn(&cfg) {
            Ok(mut child) => {
                let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
                log(&format!("démon terminé (code {code})"));
                state::init(&cfg.state_file);
                state::record_event(&cfg.state_file, "daemon_exit", "le démon est mort");
                if flag.exists() {
                    let _ = std::fs::remove_file(&flag);
                    return 0;
                }
            }
            Err(e) => log(&format!("lancement impossible : {e}")),
        }
        restarts += 1;
        if restarts > 20 {
            log("20 redémarrages échoués : arrêt du superviseur");
            return 1;
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

fn panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let where_ = info.location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "?".into());
        let payload = info.payload().downcast_ref::<&str>().map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "?".into());
        eprintln!("{} PANIC à {where_} : {payload}", stamp());
    }));
}

fn spawn(cfg: &Config) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    let log = std::fs::OpenOptions::new().create(true).append(true).open(&cfg.serve_log)?;
    let err = log.try_clone()?;
    let exe = std::env::current_exe()?;
    std::process::Command::new(exe)
        .args(["--daemon"])
        .current_dir(cfg.state_file.parent().unwrap_or(std::path::Path::new(".")))
        .stdout(std::process::Stdio::from(log))
        .stderr(std::process::Stdio::from(err))
        .creation_flags(DETACHED | NO_WINDOW)
        .spawn()
}

/// Le démon lui-même.
pub fn serve_daemon() -> i32 {
    let cfg = Config::load();
    state::init(&cfg.state_file);
    log(&format!("démon démarré (pid {})", std::process::id()));
    let g = sys::gpu();
    state::store().event("daemon_start", &format!(
        "SafeLoad démarré — VRAM libre {} Mio, RAM libre {} Mio",
        g.map(|x| x.free_mib).unwrap_or(0), sys::ram().free_mib));
    reconcile(&cfg);
    {
        let cfg = cfg.clone();
        std::thread::spawn(move || watchdog(&cfg));
    }
    {
        // Personne ne relit le drapeau d'arrêt : on le surveille ici.
        // A l'arrêt, on rend d'abord la GPU a Strata (sinon ComfyUI reste et Strata ne revient pas).
        let cfg = cfg.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(700));
            if stop_flag(&cfg).exists() {
                log("arrêt demandé : rendu de la GPU a Strata avant de sortir");
                let _ = std::fs::remove_file(stop_flag(&cfg));
                // Release synchrone : on attend qu'il se termine avant de mourir.
                let result = crate::ops::release(&cfg);
                log(&format!("release avant arrêt : {}", result.get("phase").and_then(serde_json::Value::as_str).unwrap_or("?")));
                std::process::exit(0);
            }
        });
    }
    let listener = match TcpListener::bind(("127.0.0.1", cfg.daemon_port)) {
        Ok(l) => l,
        Err(e) => { log(&format!("port {} inaccessible : {e}", cfg.daemon_port)); return 1; }
    };
    log(&format!("interface : http://127.0.0.1:{}/", cfg.daemon_port));
    for stream in listener.incoming() {
        if let Ok(stream) = stream {
            let cfg = cfg.clone();
            std::thread::spawn(move || { let _ = server::handle(stream, &cfg); });
        }
    }
    0
}

/// L'etat persiste peut mentir (demon mort en pleine session) : on le confronte.
fn reconcile(cfg: &Config) {
    let st = state::store();
    let snap = st.snapshot();
    let comfy_alive = comfy::alive(&cfg.comfy_url);
    let strata_ready = strata::ready_instance(&cfg.strata_url).ok().flatten();
    if matches!(snap.phase, Phase::ComfyGreen | Phase::ComfyStarting) && !comfy_alive {
        st.apply(|s| s.comfy_pid = None);
        st.event("reconciled", "au démarrage : ComfyUI ne répondait plus");
        if strata_ready.is_some() {
            st.apply(|s| { s.phase = Phase::StrataGreen; s.since = state::now(); });
            st.event("reconciled_ok", "Strata était chargé → lumière verte Strata");
        } else {
            let m = "au démarrage : personne sur la GPU. Refais acquire, puis release.";
            st.apply(|s| { s.phase = Phase::Error; s.last_error = Some(m.into()); });
            st.event("reconciled_error", m);
        }
    }
    if ops::BUSY.load(std::sync::atomic::Ordering::SeqCst) {
        ops::BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Surveille ComfyUI et Strata toutes les 5 s.
pub fn watchdog(cfg: &Config) {
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let st = state::store();
        let snap = st.snapshot();
        match snap.phase {
            Phase::ComfyGreen | Phase::ComfyStarting => {
                if !comfy::alive(&cfg.comfy_url) {
                    if snap.phase == Phase::ComfyGreen {
                        st.event("comfy_down", "ComfyUI ne répond plus");
                    }
                    if snap.comfy_pid.is_some() {
                        st.apply(|s| s.comfy_pid = None);
                    }
                } else {
                    let actual = comfy::pid_on_port(cfg.comfy_port);
                    if let Some(a) = actual {
                        if Some(a) != snap.comfy_pid {
                            st.apply(|s| s.comfy_pid = Some(a));
                        }
                    }
                    if comfy::device(&cfg.comfy_url).as_deref() == Some("cpu") {
                        st.event("comfy_cpu", "ComfyUI est retombé sur le CPU");
                    }
                    if snap.phase == Phase::ComfyGreen {
                        ops::guard_auto_reload(cfg);
                    }
                }
            }
            Phase::StrataGreen => {
                if comfy::alive(&cfg.comfy_url) {
                    st.event("comfy_unexpected", "ComfyUI tourne alors que Strata devrait tenir la GPU");
                }
            }
            _ => {}
        }
    }
}
