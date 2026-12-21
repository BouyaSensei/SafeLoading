//! Sequences d'etapes : acquire, release et hotload, jouees pas a pas et journalisees.
//! Un verrou interdit deux operations en parallele.

use crate::state::{self, Phase, Provider, RunKind};
use crate::{basalt, comfy, config::Config, strata, sys};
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
    st.apply(|s| {
        s.phase = Phase::Error;
        s.last_error = Some(msg.into());
        s.since = state::now();
    });
}

fn err(msg: &str) -> Value {
    json!({"ok": false, "error": msg})
}

fn abort(st: &state::Store, step: &str, msg: &str) -> Value {
    st.step_fail(step, msg);
    finish(false, Some(msg));
    fail(msg);
    err(msg)
}

fn lights(phase: Phase) -> Value {
    let [strata, comfyui, basalt] = phase.lights();
    json!({"strata": strata, "comfyui": comfyui, "basalt": basalt})
}

fn return_provider(st: &state::Store, cfg: &Config) -> Provider {
    let snap = st.snapshot();
    match snap.phase {
        Phase::StrataGreen => Provider::Strata,
        Phase::BasaltGreen => Provider::Basalt,
        _ => snap.return_provider.unwrap_or_else(|| {
            if basalt::loaded_model(cfg).is_some() { Provider::Basalt } else { Provider::Strata }
        }),
    }
}

fn release_provider(st: &state::Store) -> Provider {
    let snap = st.snapshot();
    snap.return_provider.unwrap_or(match snap.phase {
        Phase::BasaltGreen => Provider::Basalt,
        _ => Provider::Strata,
    })
}

/// Attend les files des providers joignables. Un provider éteint est ignore.
fn wait_queues(st: &state::Store, cfg: &Config) -> Result<String, String> {
    let mut detail = String::new();
    if strata::active_requests(&cfg.strata_url).is_ok() {
        let active = strata::wait_queue_empty(&cfg.strata_url, cfg.queue_wait_s)?;
        if !active.is_empty() {
            return Err(format!("{} requêtes Strata encore actives", active.len()));
        }
        detail.push_str("Strata vide");
    } else {
        st.event("strata_unavailable", "Strata invisible pendant l'attente de la file");
        detail.push_str("Strata invisible");
    }
    detail.push_str(" · ");
    if basalt::status(cfg).is_ok() {
        basalt::wait_queue_empty(cfg, cfg.queue_wait_s)?;
        detail.push_str("Basalt vide");
    } else {
        st.event("basalt_unavailable", "Basalt invisible pendant l'attente de la file");
        detail.push_str("Basalt invisible");
    }
    Ok(detail)
}

/// Decharge Strata s'il est ready. Une application absente n'empeche pas ComfyUI.
fn unload_strata(st: &state::Store, cfg: &Config) -> Result<Option<String>, String> {
    match strata::ready_instance(&cfg.strata_url) {
        Ok(Some(ins)) => {
            let id = ins["id"].as_str().unwrap_or("").to_string();
            let model = ins["model"].as_str().unwrap_or("").to_string();
            st.apply(|s| {
                s.model = Some(model.clone());
                s.instance_id = Some(id.clone());
                s.strata_port = ins["port"].as_u64();
            });
            strata::unload(&cfg.strata_url, &id)?;
            std::thread::sleep(Duration::from_secs(3));
            Ok(Some(model))
        }
        Ok(None) => Ok(None),
        Err(e) => {
            st.event("strata_unavailable", &format!("Strata invisible pendant le déchargement : {e}"));
            Ok(None)
        }
    }
}

/// Decharge Basalt et memorise son modele pour le release.
fn unload_basalt(st: &state::Store, cfg: &Config) -> Result<Option<String>, String> {
    match basalt::loaded_model(cfg) {
        Some(model) => {
            st.apply(|s| s.basalt_model = Some(model.clone()));
            basalt::unload(cfg, Some(&model))?;
            Ok(Some(model))
        }
        None => {
            if basalt::status(cfg).is_err() {
                st.event("basalt_unavailable", "Basalt invisible pendant le déchargement");
            }
            Ok(None)
        }
    }
}

fn check_space(cfg: &Config) -> Result<String, String> {
    let r = sys::ram();
    let g = sys::gpu();
    if g.as_ref().map(|x| x.free_mib < cfg.min_free_vram_mib) == Some(true)
        || r.free_mib < cfg.min_free_ram_mib
    {
        return Err(format!(
            "VRAM libre {:?} Mio (min {}), RAM {} Mio (min {})",
            g.as_ref().map(|x| x.free_mib), cfg.min_free_vram_mib, r.free_mib, cfg.min_free_ram_mib
        ));
    }
    Ok(format!(
        "{} Mio VRAM · {} Mio RAM",
        g.as_ref().map(|x| x.free_mib).unwrap_or(0), r.free_mib
    ))
}

fn stop_comfy(st: &state::Store, cfg: &Config) -> Result<bool, String> {
    if comfy::alive(&cfg.comfy_url) || st.snapshot().comfy_pid.is_some() {
        comfy::stop(cfg.comfy_port)?;
        st.apply(|s| s.comfy_pid = None);
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Acquire : passer la GPU du provider texte a ComfyUI.
pub fn acquire(cfg: &Config) -> Value {
    let st = state::store();
    let return_to = return_provider(st, cfg);
    let steps: &[(&str, &str)] = &[
        ("queue", "Attendre que les files Strata et Basalt se vident"),
        ("unload", "Décharger Strata et Basalt"),
        ("space", "Vérifier la place libre"),
        ("start", "Démarrer ComfyUI"),
        ("ready", "Attendre que ComfyUI réponde"),
        ("device", "Vérifier l'appareil CUDA"),
        ("hand", "Lumière verte à ComfyUI"),
    ];
    if let Err(e) = begin(RunKind::Acquire, steps) {
        return err(&e);
    }
    st.apply(|s| {
        s.phase = Phase::Unloading;
        s.return_provider = Some(return_to);
        s.since = state::now();
        s.last_error = None;
    });
    st.event("acquire_begin", &format!("passage de la GPU à ComfyUI — retour prévu à {}", return_to.label()));

    st.step_start("queue");
    let queue_detail = match wait_queues(st, cfg) {
        Ok(d) => d,
        Err(e) => return abort(st, "queue", &e),
    };
    st.step_done("queue", &queue_detail);

    st.step_start("unload");
    let strata_model = match unload_strata(st, cfg) {
        Ok(m) => m,
        Err(e) => return abort(st, "unload", &e),
    };
    let basalt_model = match unload_basalt(st, cfg) {
        Ok(m) => m,
        Err(e) => return abort(st, "unload", &e),
    };
    let freed = sys::gpu().map(|g| g.free_mib).unwrap_or(0);
    let names = [strata_model, basalt_model].into_iter().flatten().collect::<Vec<_>>().join(" + ");
    st.step_done("unload", &if names.is_empty() {
        format!("aucun provider texte chargé — {freed} Mio libres")
    } else {
        format!("{names} — {freed} Mio libres")
    });

    st.step_start("space");
    match check_space(cfg) {
        Ok(d) => st.step_done("space", &d),
        Err(e) => return abort(st, "space", &e),
    }

    // ComfyUI : deja lance, on ne fait qu'attendre.
    st.step_start("start");
    if comfy::alive(&cfg.comfy_url) {
        st.step_skip("start", "ComfyUI tournait déjà");
        st.step_done("ready", "déjà prêt");
    } else {
        st.apply(|s| {
            s.phase = Phase::ComfyStarting;
            s.since = state::now();
        });
        match comfy::start(cfg) {
            Ok(pid) => {
                st.apply(|s| s.comfy_pid = Some(pid));
                st.step_done("start", &format!("pid {pid}"));
            }
            Err(e) => return abort(st, "start", &e),
        }
        st.step_start("ready");
        match comfy::wait_ready(&cfg.comfy_url, cfg.comfy_start_s) {
            Ok(t) => st.step_done("ready", &format!("prêt en {t}s")),
            Err(e) => return abort(st, "ready", &e),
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
    st.apply(|s| {
        s.phase = Phase::ComfyGreen;
        s.since = state::now();
    });
    st.step_done("hand", "lumière verte à ComfyUI (code 1)");
    st.event("acquire_done", "GPU à ComfyUI");
    finish(true, None);

    // Les providers peuvent se recharger seuls si une conversation attend.
    let cfg2 = cfg.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(12));
        guard_auto_reload(&cfg2);
    });
    json!({"ok": true, "code": 1, "phase": "comfy_green", "phase_label": Phase::ComfyGreen.label(), "lights": lights(Phase::ComfyGreen)})
}

/// Urgence : tue ComfyUI immediatement, puis rend la GPU au provider memorise.
pub fn panic_stop(cfg: &Config) -> Value {
    let st = state::store();
    let snap = st.snapshot();
    let pid = comfy::pid_on_port(cfg.comfy_port).or(snap.comfy_pid);
    if pid.is_none() && !comfy::alive(&cfg.comfy_url) {
        return json!({"ok": true, "msg": "ComfyUI ne tournait pas"});
    }
    match comfy::stop(cfg.comfy_port) {
        Ok(()) => {
            st.event("panic_kill", &format!("bouton d'urgence : ComfyUI {pid:?} tue de force"));
            st.apply(|s| s.comfy_pid = None);
            let v = release(cfg);
            json!({"ok": true, "killed": pid, "release": v})
        }
        Err(e) => {
            st.event("panic_kill_failed", &e);
            json!({"ok": false, "error": e})
        }
    }
}

/// Release : rendre la GPU au provider qui la tenait avant acquire.
pub fn release(cfg: &Config) -> Value {
    let st = state::store();
    let provider = release_provider(st);
    let snap = st.snapshot();
    let strata_model = snap.model.clone();
    let basalt_model = snap.basalt_model.clone();
    let steps: &[(&str, &str)] = &[
        ("stop", "Arrêter ComfyUI"),
        ("unload", "Décharger l'ancien provider texte"),
        ("load", "Recharger le provider texte"),
        ("wait", "Attendre que le provider soit prêt"),
        ("hand", "Lumière verte au provider"),
    ];
    if let Err(e) = begin(RunKind::Release, steps) {
        return err(&e);
    }
    st.apply(|s| {
        s.phase = Phase::Returning;
        s.return_provider = Some(provider);
        s.since = state::now();
        s.last_error = None;
    });
    st.event("release_begin", &format!("retour de la GPU à {}", provider.label()));

    st.step_start("stop");
    match stop_comfy(st, cfg) {
        Ok(true) => st.step_done("stop", "ComfyUI arrêté"),
        Ok(false) => st.step_skip("stop", "ComfyUI ne tournait pas"),
        Err(e) => return abort(st, "stop", &e),
    }

    st.step_start("unload");
    let old_strata = match unload_strata(st, cfg) {
        Ok(m) => m,
        Err(e) => return abort(st, "unload", &e),
    };
    let old_basalt = match unload_basalt(st, cfg) {
        Ok(m) => m,
        Err(e) => return abort(st, "unload", &e),
    };
    let old = [old_strata, old_basalt].into_iter().flatten().collect::<Vec<_>>().join(" + ");
    st.step_done("unload", &if old.is_empty() { "aucun provider texte chargé".into() } else { old });

    st.step_start("load");
    let t0 = Instant::now();
    let result = match provider {
        Provider::Strata => {
            let model = strata_model.unwrap_or_else(|| cfg.model_fallback.clone());
            strata::load(&cfg.strata_url, &model, cfg.strata_load_s).map(|ins| {
                st.apply(|s| {
                    s.model = Some(model.clone());
                    s.instance_id = ins["id"].as_str().map(String::from);
                    s.strata_port = ins["port"].as_u64();
                });
                model
            })
        }
        Provider::Basalt => {
            let desired = basalt_model.or_else(|| cfg.basalt_model.clone()).or_else(|| basalt::desired_model(cfg));
            basalt::load(cfg, desired.as_deref(), cfg.basalt_load_s).map(|_response| {
                let model = desired.or_else(|| basalt::loaded_model(cfg));
                if let Some(model) = model.clone() {
                    st.apply(|s| s.basalt_model = Some(model));
                }
                model.unwrap_or_else(|| "Basalt".into())
            })
        }
    };
    let loaded_name = match result {
        Ok(name) => name,
        Err(e) => return abort(st, "load", &e),
    };
    let took = t0.elapsed().as_secs();
    st.step_done("load", &loaded_name);
    st.step_start("wait");
    st.step_done("wait", &format!("prêt en {took}s"));
    let phase = match provider {
        Provider::Strata => Phase::StrataGreen,
        Provider::Basalt => Phase::BasaltGreen,
    };
    st.apply(|s| {
        s.phase = phase;
        s.since = state::now();
    });
    st.step_done("hand", &format!("lumière verte à {} (code {}), {took}s", provider.label(), phase.code()));
    st.event("release_done", &format!("GPU à {} en {took}s", provider.label()));
    finish(true, None);
    json!({
        "ok": true,
        "code": phase.code(),
        "phase": phase.key(),
        "phase_label": phase.label(),
        "lights": lights(phase),
        "reload_s": took,
        "provider": provider.label(),
    })
}

/// Hotload Basalt : arret de ComfyUI et de Strata, puis /v1/load, sans redemarrer Basalt.
pub fn hotload_basalt(cfg: &Config) -> Value {
    let st = state::store();
    if BUSY.load(Ordering::SeqCst) {
        return err("une operation SafeLoad est deja en cours");
    }
    let desired = basalt::desired_model(cfg);
    let already = basalt::loaded_model(cfg);
    if !comfy::alive(&cfg.comfy_url)
        && already.is_some()
        && desired.as_deref().map(|d| already.as_deref() == Some(d)).unwrap_or(true)
    {
        let model = already.unwrap();
        st.apply(|s| {
            s.phase = Phase::BasaltGreen;
            s.return_provider = Some(Provider::Basalt);
            s.basalt_model = Some(model.clone());
            s.since = state::now();
            s.last_error = None;
        });
        return json!({"ok": true, "code": 3, "phase": "basalt_green", "phase_label": Phase::BasaltGreen.label(), "lights": lights(Phase::BasaltGreen), "msg": "Basalt est déjà chargé"});
    }

    let steps: &[(&str, &str)] = &[
        ("queue", "Attendre que les files se vident"),
        ("unload", "Décharger Strata"),
        ("stop", "Arrêter ComfyUI"),
        ("space", "Vérifier la place libre"),
        ("load", "Hotload Basalt"),
        ("hand", "Lumière verte à Basalt"),
    ];
    if let Err(e) = begin(RunKind::Hotload, steps) {
        return err(&e);
    }
    st.apply(|s| {
        s.phase = Phase::Returning;
        s.return_provider = Some(Provider::Basalt);
        s.since = state::now();
        s.last_error = None;
    });
    st.event("hotload_begin", "hotload Basalt demandé");

    st.step_start("queue");
    if let Err(e) = wait_queues(st, cfg) {
        return abort(st, "queue", &e);
    }
    st.step_done("queue", "files vides");

    st.step_start("unload");
    match unload_strata(st, cfg) {
        Ok(Some(model)) => st.step_done("unload", &model),
        Ok(None) => st.step_skip("unload", "Strata n'était pas chargé"),
        Err(e) => return abort(st, "unload", &e),
    }

    st.step_start("stop");
    match stop_comfy(st, cfg) {
        Ok(true) => st.step_done("stop", "ComfyUI arrêté"),
        Ok(false) => st.step_skip("stop", "ComfyUI ne tournait pas"),
        Err(e) => return abort(st, "stop", &e),
    }

    st.step_start("space");
    if already.is_some() {
        st.step_skip("space", "Basalt gère son propre swap de modèle");
    } else if let Err(e) = check_space(cfg) {
        return abort(st, "space", &e);
    } else {
        st.step_done("space", "place suffisante");
    }

    st.step_start("load");
    let t0 = Instant::now();
    match basalt::load(cfg, desired.as_deref(), cfg.basalt_load_s) {
        Ok(_) => {
            let model = desired.or_else(|| basalt::loaded_model(cfg));
            if let Some(model) = model.clone() {
                st.apply(|s| s.basalt_model = Some(model));
            }
            let took = t0.elapsed().as_secs();
            st.step_done("load", &format!("{} en {took}s", model.unwrap_or_else(|| "Basalt".into())));
            st.step_start("hand");
            st.apply(|s| {
                s.phase = Phase::BasaltGreen;
                s.return_provider = Some(Provider::Basalt);
                s.since = state::now();
            });
            st.step_done("hand", &format!("lumière verte à Basalt (code 3), {took}s"));
            st.event("hotload_done", &format!("Basalt chargé en {took}s"));
            finish(true, None);
            json!({"ok": true, "code": 3, "phase": "basalt_green", "phase_label": Phase::BasaltGreen.label(), "lights": lights(Phase::BasaltGreen), "reload_s": took})
        }
        Err(e) => abort(st, "load", &e),
    }
}

/// Les providers se rechargent seuls pendant ComfyUI : on les decharge de nouveau.
/// Disjoncteur : au-dela de 3 recharges, le surveillant se retire.
pub fn guard_auto_reload(cfg: &Config) {
    let st = state::store();
    let snap = st.snapshot();
    if snap.phase != Phase::ComfyGreen {
        return;
    }
    // Le run est archive a la fin d'acquire : since marque le debut de la session ComfyUI.
    let start = snap.since;
    let battles = snap.events.iter().filter(|e| {
        matches!(e.kind.as_str(), "strata_auto_reload" | "basalt_auto_reload") && e.ts >= start
    }).count();
    if battles >= 3 {
        let m = "Les providers se rechargent en boucle pendant la session ComfyUI : le surveillant se retire. Rends la GPU puis repasse par acquire.".to_string();
        st.apply(|s| {
            s.phase = Phase::Error;
            s.last_error = Some(m.clone());
        });
        st.event("breaker_open", &m);
        return;
    }
    if let Ok(Some(ins)) = strata::ready_instance(&cfg.strata_url) {
        st.event("strata_auto_reload", "Strata s'est rechargé pendant la session ComfyUI — nouvelle décharge");
        if let Some(id) = ins["id"].as_str() {
            let _ = strata::unload(&cfg.strata_url, id);
        }
    }
    if let Some(model) = basalt::loaded_model(cfg) {
        st.event("basalt_auto_reload", &format!("Basalt ({model}) s'est rechargé pendant ComfyUI — nouvelle décharge"));
        let _ = basalt::unload(cfg, Some(&model));
    }
}
