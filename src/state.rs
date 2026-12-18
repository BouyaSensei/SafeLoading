//! Etat partage, persiste a chaud, avec journal d'etapes.
//!
//! Une etape est declaree avant d'etre jouee (Pending), passe a Running pendant
//! son execution, puis Done / Failed / Skipped. L'interface lit cette liste pour
//! dessiner la sequence, donc une etape qui ne se termine jamais reste visible.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Ce que tient la GPU, et la lumiere de chaque cote.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Strata tient la GPU. Code 0.
    StrataGreen,
    /// Dechargement de Strata en cours. Code 2.
    Unloading,
    /// ComfyUI demarre. Code 2.
    ComfyStarting,
    /// ComfyUI tient la GPU. Code 1.
    ComfyGreen,
    /// Rechargement de Strata en cours. Code 2.
    Returning,
    /// Bloque, cause dans last_error. Code 9.
    Error,
}

impl Phase {
    pub fn code(&self) -> u8 {
        match self {
            Phase::StrataGreen => 0,
            Phase::ComfyGreen => 1,
            Phase::Unloading | Phase::ComfyStarting | Phase::Returning => 2,
            Phase::Error => 9,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Phase::StrataGreen => "Strata tient la GPU",
            Phase::Unloading => "Dechargement de Strata",
            Phase::ComfyStarting => "Démarrage de ComfyUI",
            Phase::ComfyGreen => "ComfyUI tient la GPU",
            Phase::Returning => "Retour de Strata",
            Phase::Error => "Bloqué",
        }
    }

    pub fn lights(&self) -> (&'static str, &'static str) {
        match self {
            Phase::StrataGreen => ("green", "red"),
            Phase::Unloading => ("yellow", "red"),
            Phase::ComfyStarting => ("red", "yellow"),
            Phase::ComfyGreen => ("red", "green"),
            Phase::Returning => ("yellow", "red"),
            Phase::Error => ("red", "red"),
        }
    }

    pub fn key(&self) -> &'static str {
        match self {
            Phase::StrataGreen => "strata_green",
            Phase::Unloading => "unloading",
            Phase::ComfyStarting => "comfy_starting",
            Phase::ComfyGreen => "comfy_green",
            Phase::Returning => "returning",
            Phase::Error => "error",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    Pending,
    Running,
    Done,
    Failed,
    Skipped,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Step {
    pub id: String,
    pub label: String,
    pub detail: String,
    pub state: StepState,
    pub started: Option<u64>,
    pub ended: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    Acquire,
    Release,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Run {
    pub id: u64,
    pub kind: RunKind,
    pub started: u64,
    pub finished: Option<u64>,
    pub ok: Option<bool>,
    pub error: Option<String>,
    pub steps: Vec<Step>,
}

impl Run {
    pub fn new(id: u64, kind: RunKind) -> Run {
        Run { id, kind, started: now(), finished: None, ok: None, error: None, steps: Vec::new() }
    }

    
    
    }

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Event {
    pub ts: u64,
    pub kind: String,
    pub msg: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Saved {
    pub phase: Phase,
    pub since: u64,
    pub model: Option<String>,
    pub instance_id: Option<String>,
    pub strata_port: Option<u64>,
    pub comfy_pid: Option<u32>,
    pub last_error: Option<String>,
    pub next_run_id: u64,
    #[serde(default)]
    pub run: Option<Run>,
    #[serde(default)]
    pub history: VecDeque<Run>,
    #[serde(default)]
    pub events: VecDeque<Event>,
}

impl Default for Saved {
    fn default() -> Self {
        Saved {
            phase: Phase::StrataGreen,
            since: now(),
            model: None,
            instance_id: None,
            strata_port: None,
            comfy_pid: None,
            last_error: None,
            next_run_id: 1,
            run: None,
            history: VecDeque::new(),
            events: VecDeque::new(),
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Snapshot {
    pub phase: Phase,
    pub phase_key: &'static str,
    pub phase_label: &'static str,
    pub code: u8,
    pub strata_light: &'static str,
    pub comfy_light: &'static str,
    pub since: u64,
    pub model: Option<String>,
    pub instance_id: Option<String>,
    pub strata_port: Option<u64>,
    pub comfy_pid: Option<u32>,
    pub last_error: Option<String>,
    pub run: Option<Run>,
    pub history: Vec<Run>,
    pub events: Vec<Event>,
}

impl Snapshot {
    fn of(s: &Saved) -> Snapshot {
        let (sl, cl) = s.phase.lights();
        Snapshot {
            phase: s.phase,
            phase_key: s.phase.key(),
            phase_label: s.phase.label(),
            code: s.phase.code(),
            strata_light: sl,
            comfy_light: cl,
            since: s.since,
            model: s.model.clone(),
            instance_id: s.instance_id.clone(),
            strata_port: s.strata_port,
            comfy_pid: s.comfy_pid,
            last_error: s.last_error.clone(),
            run: s.run.clone(),
            history: s.history.iter().rev().take(10).cloned().collect(),
            events: s.events.iter().rev().take(60).cloned().collect(),
        }
    }
}

pub struct Store {
    path: PathBuf,
    inner: Mutex<Saved>,
}

static STATE: OnceLock<Store> = OnceLock::new();

impl Store {
    fn new(path: PathBuf) -> Store {
        let saved = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Saved>(&t).ok())
            .unwrap_or_default();
        Store { path, inner: Mutex::new(saved) }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot::of(&self.inner.lock().unwrap())
    }

    /// Ecriture atomique : temporaire puis renommage, pour qu'une mort brutale
    /// ne laisse jamais un fichier tronque.
    fn persist(s: &Saved, path: &Path) {
        if let Ok(text) = serde_json::to_string_pretty(s) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, text.as_bytes()).is_ok() {
                let _ = std::fs::rename(&tmp, path);
            }
        }
    }

    pub fn apply<F>(&self, f: F) -> Snapshot
    where
        F: FnOnce(&mut Saved),
    {
        let mut s = self.inner.lock().unwrap();
        f(&mut s);
        let snap = Snapshot::of(&s);
        Self::persist(&s, &self.path);
        snap
    }

    pub fn step_start(&self, id: &str) {
        self.apply(move |s| {
            if let Some(run) = s.run.as_mut() {
                if let Some(st) = run.steps.iter_mut().find(|x| x.id == id) {
                    if st.state == StepState::Pending {
                        st.state = StepState::Running;
                        st.started = Some(now());
                    }
                }
            }
        });
    }

    pub fn step_done(&self, id: &str, detail: &str) {
        self.apply(move |s| {
            if let Some(run) = s.run.as_mut() {
                if let Some(st) = run.steps.iter_mut().find(|x| x.id == id) {
                    st.state = StepState::Done;
                    st.detail = detail.to_string();
                    st.ended = Some(now());
                }
            }
        });
    }

    pub fn step_fail(&self, id: &str, detail: &str) {
        self.apply(move |s| {
            if let Some(run) = s.run.as_mut() {
                if let Some(st) = run.steps.iter_mut().find(|x| x.id == id) {
                    st.state = StepState::Failed;
                    st.detail = detail.to_string();
                    st.ended = Some(now());
                }
            }
        });
    }

    pub fn step_skip(&self, id: &str, detail: &str) {
        self.apply(move |s| {
            if let Some(run) = s.run.as_mut() {
                if let Some(st) = run.steps.iter_mut().find(|x| x.id == id) {
                    st.state = StepState::Skipped;
                    st.detail = detail.to_string();
                    st.ended = Some(now());
                }
            }
        });
    }

    pub fn event(&self, kind: &str, msg: &str) {
        self.apply(move |s| {
            s.events.push_back(Event { ts: now(), kind: kind.to_string(), msg: msg.to_string() });
            while s.events.len() > 200 {
                s.events.pop_front();
            }
        });
    }
}

/// Ecrit un evenement sans passer par le store (utilise par le superviseur).
pub fn record_event(path: &Path, kind: &str, msg: &str) {
    let mut cur = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Saved>(&t).ok())
        .unwrap_or_default();
    cur.events.push_back(Event { ts: now(), kind: kind.to_string(), msg: msg.to_string() });
    while cur.events.len() > 200 {
        cur.events.pop_front();
    }
    Store::persist(&cur, path);
}

pub fn init(path: impl AsRef<Path>) {
    let _ = STATE.set(Store::new(path.as_ref().to_path_buf()));
}

pub fn store() -> &'static Store {
    STATE.get().expect("state non initialise : appeler state::init d'abord")
}
