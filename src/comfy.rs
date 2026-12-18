//! Pilotage de ComfyUI. Arret par PID du port, jamais par nom de process.

use crate::config::Config;
use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// PID qui ecoute sur le port via GetExtendedTcpTable (Win32 natif, pas de fenetre).
pub fn pid_on_port(port: u16) -> Option<u32> {
    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetExtendedTcpTable(pTcpTable: *mut u8, pdwSize: *mut u32, bOrder: i32, ulAf: u32, TableClass: i32, Reserved: u32) -> i32;
    }
    const AF_INET: u32 = 2;
    const TCP_TABLE_OWNER_PID_LISTENER: i32 = 3;
    // MIB_TCPROW_OWNER_PID : state(4) + localAddr(4) + localPort(4) + remoteAddr(4) + remotePort(4) + pid(4) = 24 octets
    const ROW_SIZE: usize = 24;
    let mut size: u32 = 0;
    unsafe {
        GetExtendedTcpTable(std::ptr::null_mut(), &mut size, 0, AF_INET, TCP_TABLE_OWNER_PID_LISTENER, 0);
        let mut buf = vec![0u8; size as usize];
        if GetExtendedTcpTable(buf.as_mut_ptr(), &mut size, 0, AF_INET, TCP_TABLE_OWNER_PID_LISTENER, 0) != 0 {
            return None;
        }
        let _ = *(buf.as_ptr() as *const u32) as usize;
        let rows = buf[4..].chunks_exact(ROW_SIZE);
        for row in rows {
            let local_port = u16::from_be_bytes([row[8], row[9]]) as u32;
            let pid = *(row[20..24].as_ptr() as *const u32);
            if local_port == port as u32 && pid != 0 {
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

/// Tue le PID qui ecoute sur le port via TerminateProcess (Win32 natif, pas de fenetre).
pub fn stop(port: u16) -> Result<(), String> {
    match pid_on_port(port) {
        Some(pid) => {
            #[link(name = "kernel32")]
            extern "system" {
                fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: i32, dwProcessId: u32) -> *mut std::ffi::c_void;
                fn TerminateProcess(hProcess: *mut std::ffi::c_void, uExitCode: u32) -> i32;
                fn CloseHandle(hObject: *mut std::ffi::c_void) -> i32;
            }
            const PROCESS_TERMINATE: u32 = 0x0001;
            unsafe {
                let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
                if h.is_null() {
                    return Err(format!("OpenProcess({pid}) a echoue"));
                }
                let ok = TerminateProcess(h, 1);
                CloseHandle(h);
                if ok != 0 { Ok(()) } else { Err(format!("TerminateProcess({pid}) a echoue")) }
            }
        }
        None => Ok(()),
    }
}
