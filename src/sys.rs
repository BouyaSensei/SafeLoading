//! Mesures systeme. nvidia-smi pour la GPU, GlobalMemoryStatusEx pour la RAM.
//! La structure Windows exige les 64 octets exacts : une structure tronquee
//! fait retourner 0 et laisse tous les champs a zero.

use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
mod win {
    #[repr(C)]
    pub struct MemoryStatusEx {
        pub dw_length: u32,
        pub dw_memory_load: u32,
        pub ull_total_phys: u64,
        pub ull_avail_phys: u64,
        pub ull_total_pagefile: u64,
        pub ull_avail_pagefile: u64,
        pub ull_total_virtual: u64,
        pub ull_avail_virtual: u64,
        pub ull_avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GlobalMemoryStatusEx(lpbuffer: *mut MemoryStatusEx) -> i32;
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Gpu {
    pub total_mib: u64,
    pub used_mib: u64,
    pub free_mib: u64,
    pub util_pct: u64,
    pub temp_c: u64,
    pub power_w: u64,
    pub clock_mhz: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Ram {
    pub total_mib: u64,
    pub free_mib: u64,
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn gpu() -> Option<Gpu> {
    let out = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=memory.total,memory.used,memory.free,utilization.gpu,temperature.gpu,power.draw,clocks.gr",
            "--format=csv,noheader,nounits",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let line = std::str::from_utf8(&out.stdout).ok()?.trim().to_string();
    let mut it = line.split(',').map(|s| s.trim());
    let num = |r: Option<&str>| r.unwrap_or("").replace("[Not Supported]", "").trim().parse::<u64>().ok().unwrap_or(0);
    Some(Gpu {
        total_mib: num(it.next()),
        used_mib: num(it.next()),
        free_mib: num(it.next()),
        util_pct: num(it.next()),
        temp_c: num(it.next()),
        power_w: num(it.next()),
        clock_mhz: num(it.next()),
    })
}

pub fn ram() -> Ram {
    #[cfg(windows)]
    {
        let mut m = win::MemoryStatusEx {
            dw_length: 0, dw_memory_load: 0, ull_total_phys: 0, ull_avail_phys: 0,
            ull_total_pagefile: 0, ull_avail_pagefile: 0, ull_total_virtual: 0,
            ull_avail_virtual: 0, ull_avail_extended_virtual: 0,
        };
        m.dw_length = std::mem::size_of::<win::MemoryStatusEx>() as u32;
        if unsafe { win::GlobalMemoryStatusEx(std::ptr::addr_of_mut!(m)) } == 0 {
            return Ram { total_mib: 0, free_mib: 0 };
        }
        Ram {
            total_mib: m.ull_total_phys / 1024 / 1024,
            free_mib: m.ull_avail_phys / 1024 / 1024,
        }
    }
    #[cfg(not(windows))]
    {
        Ram { total_mib: 0, free_mib: 0 }
    }
}
