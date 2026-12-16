use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug)]
pub struct GpuInfo {
    pub temp_c: u32,
    pub util: u32,
    pub power_w: f32,
}

fn smi() -> PathBuf {
    let direct = PathBuf::from(r"C:\Windows\System32\nvidia-smi.exe");
    if direct.exists() {
        direct
    } else {
        PathBuf::from("nvidia-smi")
    }
}

/// One short-lived process every gpu_poll_seconds. Nothing resident.
pub fn read() -> Option<GpuInfo> {
    let out = Command::new(smi())
        .args([
            "--query-gpu=temperature.gpu,utilization.gpu,power.draw",
            "--format=csv,noheader,nounits",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;

    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().next()?;
    let mut it = line.split(',').map(|s| s.trim());
    let temp_c = it.next()?.parse().ok()?;
    let util = it.next()?.parse().ok()?;
    let power_w = it.next()?.parse().ok()?;
    Some(GpuInfo {
        temp_c,
        util,
        power_w,
    })
}
