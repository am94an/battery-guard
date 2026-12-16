use crate::config::Config;
use crate::gpu::GpuInfo;
use crate::i18n::{self, Lang};
use crate::power::Power;
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Ok,
    Info,
    Warn,
    Critical,
}

impl Level {
    pub fn tag(self) -> &'static str {
        match self {
            Level::Ok => "OK",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Critical => "CRIT",
        }
    }

    pub fn color(self) -> (u8, u8, u8) {
        match self {
            Level::Ok => (46, 160, 67),
            Level::Info => (60, 120, 216),
            Level::Warn => (230, 160, 30),
            Level::Critical => (220, 60, 50),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Alert {
    pub id: &'static str,
    pub level: Level,
    pub title: String,
    pub body: String,
}

pub struct RuleState {
    high_soc_since: Option<Instant>,
    hot_since: Option<Instant>,
    heavy_since: Option<Instant>,
    pub session_min: f32,
    pub day: u32,
    pub deep_fired_today: bool,
    pub last_fire: HashMap<&'static str, Instant>,
}

impl Default for RuleState {
    fn default() -> Self {
        Self {
            high_soc_since: None,
            hot_since: None,
            heavy_since: None,
            session_min: 100.0,
            day: 0,
            deep_fired_today: false,
            last_fire: HashMap::new(),
        }
    }
}

fn minutes(d: u32) -> u64 {
    d as u64 * 60
}

pub fn evaluate(
    cfg: &Config,
    p: &Power,
    gpu: Option<&GpuInfo>,
    st: &mut RuleState,
    lang: Lang,
) -> Vec<Alert> {
    let mut out: Vec<Alert> = Vec::new();
    let now = Instant::now();
    let pct = p.percent.round() as i32;

    if !p.present {
        return out;
    }

    // --- 1. low battery -------------------------------------------------
    if !p.ac && p.percent <= cfg.low_battery as f32 {
        let (title, body) = i18n::low_battery(lang, pct);
        out.push(Alert {
            id: "low_battery",
            level: Level::Critical,
            title,
            body,
        });
    }

    // --- 2. parked at 100% while plugged --------------------------------
    if p.ac && p.percent >= cfg.high_soc as f32 {
        let since = *st.high_soc_since.get_or_insert(now);
        if since.elapsed().as_secs() >= minutes(cfg.high_soc_minutes) {
            let (title, body) = i18n::high_soc(lang, cfg.high_soc_minutes);
            out.push(Alert {
                id: "high_soc",
                level: Level::Warn,
                title,
                body,
            });
        }
    } else {
        st.high_soc_since = None;
    }

    // --- 3. charge cap lost ---------------------------------------------
    if p.ac && p.percent > cfg.cap_percent as f32 + 2.0 {
        let (title, body) = i18n::cap_off(lang, pct, cfg.cap_percent);
        out.push(Alert {
            id: "cap_off",
            level: Level::Warn,
            title,
            body,
        });
    }

    // --- 4. deep discharge (once per day) -------------------------------
    if !p.ac {
        st.session_min = st.session_min.min(p.percent);
        if st.session_min <= cfg.deep_discharge as f32 && !st.deep_fired_today {
            st.deep_fired_today = true;
            let (title, body) = i18n::deep_discharge(lang, pct);
            out.push(Alert {
                id: "deep_discharge",
                level: Level::Warn,
                title,
                body,
            });
        }
    } else if p.percent > 20.0 {
        st.session_min = 100.0;
    }

    // --- 5. heavy load while on battery ---------------------------------
    if !p.ac && p.watts() >= cfg.heavy_watts as f32 {
        let since = *st.heavy_since.get_or_insert(now);
        if since.elapsed().as_secs() >= 300 {
            let (title, body) = i18n::heavy_load(lang, p.watts());
            out.push(Alert {
                id: "heavy_load",
                level: Level::Warn,
                title,
                body,
            });
        }
    } else {
        st.heavy_since = None;
    }

    // --- 6. hot render while charging -----------------------------------
    match gpu {
        Some(g) if p.ac && g.temp_c >= cfg.hot_gpu_c && g.util >= 40 => {
            let since = *st.hot_since.get_or_insert(now);
            if since.elapsed().as_secs() >= minutes(cfg.hot_minutes) {
                let (title, body) = i18n::hot_render(lang, g.temp_c, cfg.hot_minutes);
                out.push(Alert {
                    id: "hot_render",
                    level: Level::Warn,
                    title,
                    body,
                });
            }
        }
        _ => st.hot_since = None,
    }

    out
}
