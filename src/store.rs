use crate::config::Config;
use crate::power::Power;
use crate::rules::Level;
use std::io::Write;
use std::path::PathBuf;
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

pub fn data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("BatteryGuard")
}

pub fn ensure_dirs() {
    let _ = std::fs::create_dir_all(data_dir().join("logs"));
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.toml")
}

pub fn local_now() -> (u16, u16, u16, u16, u16, u16) {
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        (
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond,
        )
    }
}

pub fn today_key() -> u32 {
    let (y, m, d, ..) = local_now();
    y as u32 * 10000 + m as u32 * 100 + d as u32
}

// ---------------------------------------------------------------------------
// CSV in the same shape as the MSI AI_Battery logs, so existing analysis
// scripts keep working unchanged.
//   LogTime,DesignCapacity,FullChargedCapacity,AC/DC,LifePercent
// ---------------------------------------------------------------------------
pub fn append_csv(p: &Power, cfg: &Config) {
    if !p.present {
        return;
    }
    let (y, m, d, hh, mm, ss) = local_now();
    let path = data_dir().join("logs").join(format!("{y}{m:02}_log.csv"));
    let fresh = !path.exists();

    let mut s = String::new();
    if fresh {
        s.push_str("LogTime,DesignCapacity,FullChargedCapacity,AC/DC,LifePercent\n");
    }
    s.push_str(&format!(
        "{y}/{m:02}/{d:02} {hh:02}:{mm:02}:{ss:02},{},{},{},{}\n",
        cfg.design_mwh,
        p.full_mwh,
        if p.ac { "AC" } else { "DC" },
        p.percent.round() as i32
    ));

    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = f.write_all(s.as_bytes());
    }
}

// ---------------------------------------------------------------------------
// Human readable event log
// ---------------------------------------------------------------------------
pub fn event(level: Level, id: &str, msg: &str) {
    let (y, m, d, hh, mm, ss) = local_now();
    let path = data_dir().join("events.log");
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > 2_000_000 {
            let _ = std::fs::rename(&path, data_dir().join("events.old.log"));
        }
    }
    let line = format!(
        "{y}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02} | {:<4} | {:<15} | {msg}\n",
        level.tag(),
        id
    );
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = f.write_all(line.as_bytes());
    }
}
