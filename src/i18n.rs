//! Every user-facing string, in Arabic and English.
//!
//! The app is fully bilingual: menu, tray tooltip and alert titles/bodies.
//! Language is persisted in config.toml and can be switched from the tray menu.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Ar,
    En,
}

impl Lang {
    pub fn from_code(s: &str) -> Lang {
        if s.trim().eq_ignore_ascii_case("en") {
            Lang::En
        } else {
            Lang::Ar
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Ar => "ar",
            Lang::En => "en",
        }
    }

    pub fn t(self) -> &'static Text {
        match self {
            Lang::Ar => &AR,
            Lang::En => &EN,
        }
    }
}

pub struct Text {
    // menu
    pub status_ac: &'static str,
    pub status_bat: &'static str,
    pub menu_help: &'static str,
    pub menu_snooze: &'static str,
    pub menu_reload: &'static str,
    pub menu_report: &'static str,
    pub menu_dir: &'static str,
    pub menu_cfg: &'static str,
    pub menu_lang: &'static str,
    pub menu_tray: &'static str,
    pub menu_autostart: &'static str,
    pub menu_exit: &'static str,
    // confirmations (balloons, not persisted in Action Center)
    pub snooze_title: &'static str,
    pub snooze_body: &'static str,
    pub reload_title: &'static str,
    pub reload_body: &'static str,
    pub autostart_title: &'static str,
    pub autostart_on: &'static str,
    pub autostart_off: &'static str,
    pub lang_title: &'static str,
    pub tray_title: &'static str,
    pub tray_done: &'static str,
    // test
    pub test_title: &'static str,
    pub test_body: &'static str,
}

const AR: Text = Text {
    status_ac: "AC",
    status_bat: "بطارية",
    menu_help: "شرح البرنامج",
    menu_snooze: "إسكات ساعة",
    menu_reload: "إعادة تحميل الإعدادات",
    menu_report: "تقرير البطارية",
    menu_dir: "فتح مجلد البيانات",
    menu_cfg: "فتح الإعدادات",
    menu_lang: "اللغة",
    menu_tray: "ثبّت الأيقونة جنب الساعة",
    menu_autostart: "ابدأ مع الويندوز",
    menu_exit: "خروج",
    snooze_title: "مسكت ساعة",
    snooze_body: "مش هزعّجك لمدة ساعة.",
    reload_title: "الإعدادات",
    reload_body: "اتحمّلت من جديد.",
    autostart_title: "البدء مع الويندوز",
    autostart_on: "اتفعّل.",
    autostart_off: "اتقفل.",
    lang_title: "اللغة",
    tray_title: "الأيقونة",
    tray_done: "الأيقونة اتحطت جنب الساعة. لو لسه مستخبية، اعمل خروج ودخول.",
    test_title: "Battery Guard",
    test_body: "التنبيهات شغالة — وهتلاقي الرسالة دي في مركز الإشعارات.",
};

const EN: Text = Text {
    status_ac: "AC",
    status_bat: "battery",
    menu_help: "How it works",
    menu_snooze: "Snooze 1 hour",
    menu_reload: "Reload settings",
    menu_report: "Battery report",
    menu_dir: "Open data folder",
    menu_cfg: "Open settings",
    menu_lang: "Language",
    menu_tray: "Pin icon next to clock",
    menu_autostart: "Start with Windows",
    menu_exit: "Exit",
    snooze_title: "Snoozed",
    snooze_body: "Quiet for one hour.",
    reload_title: "Settings",
    reload_body: "Reloaded from disk.",
    autostart_title: "Start with Windows",
    autostart_on: "Enabled.",
    autostart_off: "Disabled.",
    lang_title: "Language",
    tray_title: "Tray icon",
    tray_done: "Pinned next to the clock. If it is still hidden, sign out and back in.",
    test_title: "Battery Guard",
    test_body: "Notifications are working — this message is in the Notification Center.",
};

// ---------------------------------------------------------------------------
// Alert text
// ---------------------------------------------------------------------------
pub fn low_battery(lang: Lang, pct: i32) -> (String, String) {
    match lang {
        Lang::Ar => (
            "وصّل الشاحن".into(),
            format!("البطارية {pct}% — نزّلتها كفاية."),
        ),
        Lang::En => (
            "Plug in".into(),
            format!("Battery at {pct}% — you've drained it enough."),
        ),
    }
}

pub fn high_soc(lang: Lang, minutes: u32) -> (String, String) {
    match lang {
        Lang::Ar => (
            "بطارية على 100%".into(),
            format!("مشحونة كاملة وموصولة من {minutes} دقيقة. الحرارة + 100% هما اللي بياكلوا البطارية."),
        ),
        Lang::En => (
            "Battery at 100%".into(),
            format!("Full and plugged in for {minutes} minutes. Heat plus 100% is what eats the battery."),
        ),
    }
}

pub fn cap_off(lang: Lang, pct: i32, cap: u8) -> (String, String) {
    match lang {
        Lang::Ar => (
            "حد الشحن متطفي".into(),
            format!("البطارية {pct}% والحد المفروض {cap}%. MSI Center > System Diagnosis > Battery Master > Best for Battery."),
        ),
        Lang::En => (
            "Charge cap is off".into(),
            format!("Battery at {pct}% but the cap should be {cap}%. MSI Center > System Diagnosis > Battery Master > Best for Battery."),
        ),
    }
}

pub fn deep_discharge(lang: Lang, pct: i32) -> (String, String) {
    match lang {
        Lang::Ar => (
            "تفريغ عميق".into(),
            format!("نزلت لـ{pct}%. متعملهاش تاني النهاردة."),
        ),
        Lang::En => (
            "Deep discharge".into(),
            format!("Dropped to {pct}%. Don't do it again today."),
        ),
    }
}

pub fn heavy_load(lang: Lang, watts: f32) -> (String, String) {
    match lang {
        Lang::Ar => (
            "حمل تقيل على البطارية".into(),
            format!("بتسحب {:.0} واط من البطارية. وصّل الشاحن أحسن.", watts),
        ),
        Lang::En => (
            "Heavy load on battery".into(),
            format!("Drawing {watts:.0} W from the battery. Better plug in."),
        ),
    }
}

pub fn hot_render(lang: Lang, c: u32, minutes: u32) -> (String, String) {
    match lang {
        Lang::Ar => (
            "الكارت سخّن البطارية".into(),
            format!("GPU {c}°C لمدة {minutes} دقيقة وإنت على الشاحن. خد بريك أو حسّن التهوية."),
        ),
        Lang::En => (
            "GPU is heating the battery".into(),
            format!("GPU at {c}°C for {minutes} minutes while charging. Take a break or improve airflow."),
        ),
    }
}
