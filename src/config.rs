use serde::{Deserialize, Serialize};
use std::path::Path;

pub const DEFAULT_TOML: &str = r#"# ============================================================
#  Battery Guard - الإعدادات
#  عدّل القيم واحفظ، وبعدها من قائمة الأيقونة: "إعادة تحميل الإعدادات"
# ============================================================

# اللغة: ar أو en (وبتتغيّر من القائمة كمان)
language = "ar"

# السعة التصميمية للبطارية بالـ mWh (من تقرير البطارية)
design_mwh = 52007

# حد الشحن اللي متوقعه (Best for Battery). لو الشحن عدّاه -> تنبيه
cap_percent = 60

# تنبيه لما البطارية توصل لكام في المية وهي شغالة على البطارية
low_battery = 25

# تنبيه لو فضلت على الشاحن فوق النسبة دي لمدة كذا دقيقة
high_soc = 98
high_soc_minutes = 45

# تنبيه حرارة الرندر: كام درجة + كام دقيقة
hot_gpu_c = 80
hot_minutes = 20

# تنبيه الحمل التقيل على البطارية (واط)
heavy_watts = 30

# اعتبر الجلسة "تفريغ عميق" لو نزلت تحت كذا (مرة واحدة في اليوم)
deep_discharge = 10

# ترددات القياس بالثواني
poll_seconds = 15
gpu_poll_seconds = 60
sample_seconds = 300

# أقل مدة بين تكرار نفس التنبيه (دقايق)
cooldown_minutes = 5
"#;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub language: String,
    pub design_mwh: u32,
    pub cap_percent: u8,
    pub low_battery: u8,
    pub high_soc: u8,
    pub high_soc_minutes: u32,
    pub hot_gpu_c: u32,
    pub hot_minutes: u32,
    pub heavy_watts: u32,
    pub deep_discharge: u8,
    pub poll_seconds: u64,
    pub gpu_poll_seconds: u64,
    pub sample_seconds: u64,
    pub cooldown_minutes: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: "ar".into(),
            design_mwh: 52007,
            cap_percent: 60,
            low_battery: 25,
            high_soc: 98,
            high_soc_minutes: 45,
            hot_gpu_c: 80,
            hot_minutes: 20,
            heavy_watts: 30,
            deep_discharge: 10,
            poll_seconds: 15,
            gpu_poll_seconds: 60,
            sample_seconds: 300,
            cooldown_minutes: 5,
        }
    }
}

impl Config {
    pub fn poll_seconds(&self) -> u64 {
        self.poll_seconds.clamp(5, 3600)
    }
}

pub fn load(path: &Path) -> Config {
    if !path.exists() {
        let _ = std::fs::write(path, DEFAULT_TOML);
    }
    match std::fs::read_to_string(path) {
        Ok(s) => match toml::from_str::<Config>(&s) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("config parse error: {e}");
                Config::default()
            }
        },
        Err(_) => Config::default(),
    }
}

/// Rewrites only the `language` line, so the Arabic comments in config.toml
/// survive a language switch.
pub fn set_language(path: &Path, code: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let mut out = String::with_capacity(text.len() + 32);
    let mut found = false;
    for line in text.lines() {
        let t = line.trim_start();
        if !found && t.starts_with("language") && t.contains('=') {
            out.push_str(&format!("language = \"{code}\""));
            found = true;
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    if !found {
        out.push_str(&format!("\nlanguage = \"{code}\"\n"));
    }
    std::fs::write(path, out).is_ok()
}
