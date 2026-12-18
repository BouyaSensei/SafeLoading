//! Sequences d'etapes : acquire et release, jouees pas a pas et journalisees.
//! Un verrou interdit deux operations en parallele.

use crate::state::{self, Phase, RunKind};
use crate::{comfy, config::Config, strata, sys};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub static BUSY: AtomicBool = AtomicBool::new(false);

/// Ouvre une sequence : etapes declarees d'avance, toutes a Pending.
pub fn begin(kind: RunKind, steps: &[(&str, &str)]) -> Result<(), String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("une operation SafeLoad est deja en cours".into());
    }
    state::store().apply(move |s| {
        s.run = Some(state::Run::new(s.next_run_id, kind));
        s.next_run_id += 1;
        if let Some(run) = s.run.as_mut() {
            for (id, label) in steps {
                run.steps.push(state::Step {
                    id: id.to_string(),
                    label: label.to_string(),
                    detail: String::new(),
                    state: state::StepState::Pending,
                    started: None,
                    ended: None,
                });
            }
        }
    });
    Ok(())
}

pub fn finish(ok: bool, error: Option<&str>) {
    state::store().apply(move |s| {
        if let Some(mut run) = s.run.take() {
            run.finished = Some(state::now());
            run.ok = Some(ok);
            run.error = error.map(String::from);
            s.history.push_back(run);
            while s.history.len() > 20 {
                s.history.pop_front();
            }
        }
    });
    BUSY.store(false, Ordering::SeqCst);
}

fn fail(msg: &str) {
    let st = state::store();
    st.event("operation_failed", msg);
    st.apply(|s| { s.phase = Phase::Error; s.last_error = Some(msg.into()); s.since = state::now(); });
}

fn err(msg: &str) -> Value {
    json!({ "ok": false, "error": msg })
}

fn run_id() -> u64 {
    state::store().snapshot().run.as_ref().map(|r| r.id).unwrap_or(0)
}

/// Acquire : passer la GPU de Strata a ComfyUI.
pub fn acquire(cfg: &Config) -> Value {
    let st = state::store();
    let steps: &[(&str, &str)] = &[
        ("queue", "Attendre que la file Strata se vide"),
        ("unload", "Décharger Strata"),
        ("space", "Vérifier la place libre"),
        ("start", "Démarrer ComfyUI"),
        ("ready", "Attendre que ComfyUI réponde"),
        ("device", "Vérifier l'appareil CUDA"),
        ("hand", "Lumière verte à ComfyUI"),
    ];
    if let Err(e) = begin(RunKind::Acquire, steps) {
        return err(&e);
    }
    st.apply(|s| { s.phase = Phase::Unloading; s.since = state::now(); s.last_error = None; });
    st.event("acquire_begin", "passage de la GPU à ComfyUI");

    st.step_start("queue");
    let active = match strata::wait_queue_empty(&cfg.strata_url, cfg.queue_wait_s) {
        Ok(a) => a,
        Err(e) => { st.step_fail("queue", &e); finish(false, Some(&e)); return err(&e); }
    };
    if !active.is_empty() {
        let m = format!("{} requêtes Strata encore actives", active.len());
        st.step_fail("queue", &m); finish(false, Some(&m));
        return err(&m);
    }
    st.step_done("queue", "file vide");

    st.step_start("unload");
    let _model = match strata::ready_instance(&cfg.strata_url) {
        Ok(Some(ins)) => {
            let id = ins["id"].as_str().unwrap_or("").to_string();
            let m = ins["model"].as_str().unwrap_or("").to_string();
            st.apply(|s| { s.model = Some(m.clone()); s.instance_id = Some(id.clone()); s.strata_port = ins["port"].as_u64(); });
            if let Err(e) = strata::unload(&cfg.strata_url, &id) {
                st.step_fail("unload", &e); finish(false, Some(&e)); return err(&e);
            }
            std::thread::sleep(Duration::from_secs(3));
            let freed = sys::gpu().map(|g| g.free_mib).unwrap_or(0);
            st.step_done("unload", &format!("{m} — {freed} Mio libres"));
            m
        }
        Ok(None) => { st.step_skip("unload", "Strata n'était pas chargé"); "inconnu".into() }
        Err(e) => { st.step_fail("unload", &e); finish(false, Some(&e)); return err(&e); }
    };

    st.step_start("space");
    let r = sys::ram();
    let g = sys::gpu();
    if g.as_ref().map(|x| x.free_mib < cfg.min_free_vram_mib) == Some(true) || r.free_mib < cfg.min_free_ram_mib {
        let m = format!("VRAM libre {:?} Mio (min {}), RAM {} Mio (min {})",
            g.as_ref().map(|x| x.free_mib), cfg.min_free_vram_mib, r.free_mib, cfg.min_free_ram_mib);
        st.step_fail("space", &m); finish(false, Some(&m));
        return err(&m);
    }
    st.step_done("space", &format!("{} Mio VRAM · {} Mio RAM", g.as_ref().map(|x| x.free_mib).unwrap_or(0), r.free_mib));

    // ComfyUI : deja lance, on ne fait qu'attendre.
    st.step_start("start");
    if comfy::alive(&cfg.comfy_url) {
        st.step_skip("start", "ComfyUI tournait déjà");
        st.step_done("ready", "déjà prêt");
    } else {
        st.apply(|s| { s.phase = Phase::ComfyStarting; s.since = state::now(); });
        match comfy::start(cfg) {
            Ok(pid) => { st.apply(|s| s.comfy_pid = Some(pid)); st.step_done("start", &format!("pid {pid}")); }
            Err(e) => { st.step_fail("start", &e); finish(false, Some(&e)); return err(&e); }
        }
        st.step_start("ready");
        match comfy::wait_ready(&cfg.comfy_url, cfg.comfy_start_s) {
            Ok(t) => st.step_done("ready", &format!("prêt en {t}s")),
            Err(e) => { st.step_fail("ready", &e); finish(false, Some(&e)); return err(&e); }
        }
    }

    st.step_start("device");
    match comfy::device(&cfg.comfy_url) {
        Some(d) if d.starts_with("cuda") => st.step_done("device", &d),
        Some(_d) => {
            st.step_skip("device", "tombe sur le CPU");
            st.event("comfy_cpu", "ComfyUI tourne sur le CPU : la GPU n'est pas libre");
        }
        None => st.step_skip("device", "appareil inconnu"),
    }

    st.step_start("hand");
    let took = run_id();
    let _ = took;
    st.apply(|s| { s.phase = Phase::ComfyGreen; s.since = state::now(); });
    st.step_done("hand", "lumière verte à ComfyUI (code 1)");
    st.event("acquire_done", "GPU à ComfyUI");
    finish(true, None);

    // Strata se recharge seul si une conversation attend : on le voit, on le décharge.
    let cfg2 = cfg.clone();
    std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(12)); guard_auto_reload(&cfg2); });
    json!({ "ok": true, "code": 1, "phase": "comfy_green", "lights": {"strata": "red", "comfyui": "green"} })
}

/// Urgence : tue ComfyUI immediatement (TerminateProcess), puis rend la GPU a Strata.
pub fn panic_stop(cfg: &Config) -> Value {
    let st = state::store();
    let snap = st.snapshot();
    let pid = comfy::pid_on_port(cfg.comfy_port).or(snap.comfy_pid);
    if pid.is_none() && !comfy::alive(&cfg.comfy_url) {
        return json!({ "ok": true, "msg": "ComfyUI ne tournait pas" });
    }
    match comfy::stop(cfg.comfy_port) {
        Ok(()) => {
            st.event("panic_kill", &format!("bouton d'urgence : ComfyUI {pid:?} tue de force"));
            st.apply(|s| s.comfy_pid = None);
            // Puis rendu normal de la GPU a Strata (le release re-verifie, skip si deja tue).
            let v = release(cfg);
            json!({ "ok": true, "killed": pid, "release": v })
        }
        Err(e) => {
            st.event("panic_kill_failed", &e);
            json!({ "ok": false, "error": e })
        }
    }
}

/// Release : rendre la GPU a Strata.
pub fn release(cfg: &Config) -> Value {
    let st = state::store();
    let steps: &[(&str, &str)] = &[
        ("stop", "Arrêter ComfyUI"),
        ("load", "Recharger Strata"),
        ("wait", "Attendre que Strata soit prêt"),
        ("hand", "Lumière verte à Strata"),
    ];
    if let Err(e) = begin(RunKind::Release, steps) {
        return err(&e);
    }
    st.apply(|s| { s.phase = Phase::Returning; s.since = state::now(); s.last_error = None; });
    st.event("release_begin", "retour de la GPU à Strata");

    st.step_start("stop");
    if comfy::alive(&cfg.comfy_url) || st.snapshot().comfy_pid.is_some() {
        match comfy::stop(cfg.comfy_port) {
            Ok(()) => { st.step_done("stop", "ComfyUI arrêté"); st.apply(|s| s.comfy_pid = None); }
            Err(e) => { st.step_fail("stop", &e); finish(false, Some(&e)); return err(&e); }
        }
    } else {
        st.step_skip("stop", "ComfyUI ne tournait pas");
    }

    let model = st.snapshot().model.unwrap_or_else(|| cfg.model_fallback.clone());
    st.step_start("load");
    let t0 = Instant::now();
    match strata::load(&cfg.strata_url, &model, cfg.strata_load_s) {
        Ok(ins) => {
            let took = t0.elapsed().as_secs();
            st.apply(|s| {
                s.model = Some(model.clone());
                s.instance_id = ins["id"].as_str().map(String::from);
                s.strata_port = ins["port"].as_u64();
            });
            st.step_done("load", &model);
            st.step_start("wait");
            st.step_done("wait", &format!("prêt en {took}s"));
            st.apply(|s| { s.phase = Phase::StrataGreen; s.since = state::now(); });
            st.step_done("hand", &format!("lumière verte à Strata (code 0), {took}s"));
            st.event("release_done", &format!("GPU à Strata en {took}s"));
            finish(true, None);
            json!({ "ok": true, "code": 0, "phase": "strata_green", "lights": {"strata": "green", "comfyui": "red"}, "reload_s": took })
        }
        Err(e) => {
            st.step_fail("load", &e);
            finish(false, Some(&e));
            fail(&e);
            err(&e)
        }
    }
}

/// Strata se recharge seul pendant la session ComfyUI : on le décharge de nouveau.
/// Disjoncteur : au-dela de 3 recharges, le surveillant se retire.
pub fn guard_auto_reload(cfg: &Config) {
    let st = state::store();
    let snap = st.snapshot();
    if snap.phase != Phase::ComfyGreen {
        return;
    }
    let start = snap.run.as_ref().map(|r| r.started).unwrap_or(0);
    let battles = snap.events.iter().filter(|e| e.kind == "strata_auto_reload" && e.ts >= start).count();
    if battles >= 3 {
        let m = "Strata se recharge en boucle pendant la session ComfyUI : le surveillant se retire. Rends la GPU puis repasse par acquire.".to_string();
        st.apply(|s| { s.phase = Phase::Error; s.last_error = Some(m.clone()); });
        st.event("breaker_open", &m);
        return;
    }
    if let Ok(Some(ins)) = strata::ready_instance(&cfg.strata_url) {
        st.event("strata_auto_reload", "Strata s'est rechargé pendant la session ComfyUI — nouvelle décharge");
        if let Some(id) = ins["id"].as_str() {
            let _ = strata::unload(&cfg.strata_url, id);
        }
    }
}
