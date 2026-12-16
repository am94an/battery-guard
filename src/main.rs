#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod gpu;
mod i18n;
mod power;
mod rules;
mod store;
mod toast;
mod ui;

use config::Config;
use gpu::GpuInfo;
use i18n::Lang;
use power::Power;
use rules::{Level, RuleState};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const ID_SNOOZE: u32 = 110;
const ID_RELOAD: u32 = 111;
const ID_REPORT: u32 = 112;
const ID_HELP: u32 = 113;
const ID_OPEN_DIR: u32 = 120;
const ID_OPEN_CFG: u32 = 121;
const ID_AUTOSTART: u32 = 130;
const ID_LANG_AR: u32 = 140;
const ID_LANG_EN: u32 = 141;
const ID_TRAYFIX: u32 = 142;
const ID_EXIT: u32 = 199;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VAL: &str = "BatteryGuard";

/// Animated bilingual explainer, embedded so the exe stays self-contained.
const EXPLAINER: &str = include_str!("../explainer/index.html");

fn show_help() {
    let path = store::data_dir().join("explainer.html");
    let _ = std::fs::write(&path, EXPLAINER);
    open_path(&path);
}

// ---------------------------------------------------------------------------
// App state
// ---------------------------------------------------------------------------
struct App {
    cfg: Config,
    st: RuleState,
    hwnd: HWND,
    hicon: isize,
    gpu: Option<GpuInfo>,
    snooze_until: Option<Instant>,
    last_balloon: Instant,
    last_gpu: Instant,
    last_csv: Instant,
    icon_level: Level,
    promoted: bool,
}

static mut APP: *mut App = std::ptr::null_mut();
static mut TASKBAR_CREATED: u32 = 0;

fn app<'a>() -> &'a mut App {
    unsafe { &mut *APP }
}

impl App {
    fn tick(&mut self) {
        let p = power::read();

        if !self.promoted {
            if let Ok(exe) = std::env::current_exe() {
                self.promoted = ui::promote_tray(&exe);
                if self.promoted {
                    store::event(Level::Info, "tray", "promoted=1");
                }
            }
        }

        if p.ac && self.last_gpu.elapsed().as_secs() >= self.cfg.gpu_poll_seconds {
            self.gpu = gpu::read();
            self.last_gpu = Instant::now();
        }
        if !p.ac {
            self.gpu = None;
        }

        self.roll_day();

        let lang = self.lang();
        let alerts = rules::evaluate(&self.cfg, &p, self.gpu.as_ref(), &mut self.st, lang);

        let level = alerts.iter().map(|a| a.level).max().unwrap_or(Level::Ok);
        if level != self.icon_level {
            self.set_icon(level);
        }

        let snoozed = self
            .snooze_until
            .map(|t| t > Instant::now())
            .unwrap_or(false);

        if !snoozed && self.last_balloon.elapsed().as_secs() >= 45 {
            let cd = self.cfg.cooldown_minutes as u64 * 60;
            for a in &alerts {
                let ready = self
                    .st
                    .last_fire
                    .get(a.id)
                    .map(|t| t.elapsed().as_secs() >= cd)
                    .unwrap_or(true);
                if !ready {
                    continue;
                }
                self.st.last_fire.insert(a.id, Instant::now());
                self.notify(&a.title, &a.body, a.level);
                store::event(a.level, a.id, &a.body);
                self.last_balloon = Instant::now();
                break;
            }
        }

        if self.last_csv.elapsed().as_secs() >= self.cfg.sample_seconds {
            store::append_csv(&p, &self.cfg);
            self.last_csv = Instant::now();
        }

        ui::tray_set_tip(self.hwnd, &self.tip(&p));
    }

    fn lang(&self) -> Lang {
        Lang::from_code(&self.cfg.language)
    }

    /// Real alerts go to the Notification Center; balloons are only a fallback.
    fn notify(&self, title: &str, body: &str, level: Level) {
        if let Err(e) = toast::show(title, body) {
            store::event(Level::Info, "toast_fail", &e);
            ui::balloon(self.hwnd, title, body, level);
        }
    }

    fn tip(&self, p: &Power) -> String {
        let mut s = format!("{:.0}% · {:.0}W", p.percent, p.watts());
        if p.ac {
            s.push_str(" · ");
            s.push_str(self.lang().t().status_ac);
        }
        if let Some(g) = &self.gpu {
            s.push_str(&format!(" · {}°C", g.temp_c));
        }
        s
    }

    fn roll_day(&mut self) {
        let d = store::today_key();
        if d != self.st.day {
            self.st.day = d;
            self.st.deep_fired_today = false;
        }
    }

    fn set_icon(&mut self, level: Level) {
        let new = ui::make_icon(level);
        if new != 0 {
            ui::tray_set_icon(self.hwnd, new);
            ui::drop_icon(self.hicon);
            self.hicon = new;
        }
        self.icon_level = level;
    }

    fn show_menu(&mut self) {
        let p = power::read();
        let lang = self.lang();
        let t = lang.t();
        let status = format!(
            "{:.0}% · {} · {:.0}W{}",
            p.percent,
            if p.ac { t.status_ac } else { t.status_bat },
            p.watts(),
            match &self.gpu {
                Some(g) => format!(" · {}°C", g.temp_c),
                None => String::new(),
            }
        );

        let m = ui::new_menu();
        ui::item_disabled(m, &status);
        ui::sep(m);
        ui::item(m, ID_HELP, t.menu_help);
        ui::sep(m);
        ui::item(m, ID_SNOOZE, t.menu_snooze);
        ui::item(m, ID_RELOAD, t.menu_reload);
        ui::sep(m);

        ui::item(m, ID_REPORT, t.menu_report);
        ui::item(m, ID_OPEN_DIR, t.menu_dir);
        ui::item(m, ID_OPEN_CFG, t.menu_cfg);
        let lsub = ui::submenu(m, t.menu_lang);
        ui::item_check(lsub, ID_LANG_AR, "العربية", lang == Lang::Ar);
        ui::item_check(lsub, ID_LANG_EN, "English", lang == Lang::En);
        ui::item_check(m, ID_AUTOSTART, t.menu_autostart, autostart_enabled());
        ui::item(m, ID_TRAYFIX, t.menu_tray);
        ui::sep(m);
        ui::item(m, ID_EXIT, t.menu_exit);

        let cmd = ui::popup(m, self.hwnd);
        if cmd != 0 {
            self.handle_cmd(cmd);
        }
    }

    fn handle_cmd(&mut self, id: u32) {
        match id {
            ID_SNOOZE => {
                let t = self.lang().t();
                self.snooze_until = Some(Instant::now() + Duration::from_secs(3600));
                ui::balloon(self.hwnd, t.snooze_title, t.snooze_body, Level::Info);
                store::event(Level::Info, "snooze", "1h");
            }
            ID_RELOAD => {
                self.cfg = config::load(&store::config_path());
                let t = self.lang().t();
                ui::balloon(self.hwnd, t.reload_title, t.reload_body, Level::Info);
            }
            ID_REPORT => battery_report(),
            ID_HELP => show_help(),
            ID_OPEN_DIR => open_path(&store::data_dir()),
            ID_OPEN_CFG => open_path(&store::config_path()),
            ID_LANG_AR | ID_LANG_EN => {
                let code = if id == ID_LANG_AR { "ar" } else { "en" };
                config::set_language(&store::config_path(), code);
                self.cfg = config::load(&store::config_path());
                let t = self.lang().t();
                ui::balloon(
                    self.hwnd,
                    t.lang_title,
                    if code == "ar" {
                        "العربية"
                    } else {
                        "English"
                    },
                    Level::Info,
                );
                store::event(Level::Info, "lang", code);
            }
            ID_TRAYFIX => {
                let ok = std::env::current_exe()
                    .map(|e| ui::promote_tray(&e))
                    .unwrap_or(false);
                let t = self.lang().t();
                ui::balloon(self.hwnd, t.tray_title, t.tray_done, Level::Info);
                store::event(
                    Level::Info,
                    "tray",
                    if ok { "promote=ok" } else { "promote=no-entry" },
                );
            }
            ID_AUTOSTART => {
                let on = !autostart_enabled();
                set_autostart(on);
                let t = self.lang().t();
                ui::balloon(
                    self.hwnd,
                    t.autostart_title,
                    if on { t.autostart_on } else { t.autostart_off },
                    Level::Info,
                );
            }
            ID_EXIT => unsafe {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            },
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Window
// ---------------------------------------------------------------------------
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Explorer restarted: the tray icon is gone, put it back.
    if msg != 0 && msg == TASKBAR_CREATED {
        let a = app();
        ui::tray_add(a.hwnd, a.hicon, "Battery Guard");
        return 0;
    }

    match msg {
        WM_TIMER => {
            app().tick();
            0
        }
        ui::WM_TRAY => {
            let ev = (lp as u32) & 0xFFFF;
            match ev {
                WM_RBUTTONUP | WM_CONTEXTMENU => app().show_menu(),
                WM_LBUTTONDBLCLK => open_path(&store::data_dir()),
                _ => {}
            }
            0
        }
        WM_COMMAND => {
            let id = (wp & 0xFFFF) as u32;
            app().handle_cmd(id);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            ui::tray_remove(hwnd);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn create_window() -> HWND {
    let hinst = GetModuleHandleW(std::ptr::null());
    let cls = ui::wide("BatteryGuardWndClass");

    let mut wc: WNDCLASSW = std::mem::zeroed();
    wc.lpfnWndProc = Some(wndproc);
    wc.hInstance = hinst;
    wc.lpszClassName = cls.as_ptr();
    RegisterClassW(&wc);

    let title = ui::wide("Battery Guard");
    CreateWindowExW(
        0,
        cls.as_ptr(),
        title.as_ptr(),
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        hinst,
        std::ptr::null(),
    )
}

// ---------------------------------------------------------------------------
// Autostart
// ---------------------------------------------------------------------------
fn autostart_enabled() -> bool {
    let key = ui::wide(RUN_KEY);
    let val = ui::wide(RUN_VAL);
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut _,
            &mut size,
        )
    };
    rc == 0
}

fn set_autostart(on: bool) {
    let key = ui::wide(RUN_KEY);
    let val = ui::wide(RUN_VAL);
    if on {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let text = format!("\"{}\"", exe.display());
        let data: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                val.as_ptr(),
                REG_SZ,
                data.as_ptr() as *const _,
                (data.len() * 2) as u32,
            );
        }
    } else {
        unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), val.as_ptr());
        }
    }
}

fn ensure_autostart() {
    let flag = store::data_dir().join("autostart.flag");
    if flag.exists() {
        return;
    }
    set_autostart(true);
    let _ = std::fs::write(&flag, "1");
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------
fn open_path(p: &Path) {
    let op = ui::wide("open");
    let file = ui::wide(&p.to_string_lossy());
    unsafe {
        ShellExecuteW(
            0,
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

fn battery_report() {
    let out = store::data_dir().join("battery-report.html");
    let _ = std::process::Command::new("powercfg")
        .args(["/batteryreport", "/output"])
        .arg(&out)
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    open_path(&out);
}

// ---------------------------------------------------------------------------
// Self test
// ---------------------------------------------------------------------------
fn once() {
    let cfg = config::load(&store::config_path());
    let p = power::read();
    let g = gpu::read();

    let mut out = String::new();
    out.push_str("--- Battery Guard self test ---\n");
    out.push_str(&format!("data dir : {}\n", store::data_dir().display()));
    out.push_str(&format!("config   : {}\n", store::config_path().display()));
    out.push_str(&format!("present  : {}\n", p.present));
    out.push_str(&format!("AC       : {}\n", p.ac));
    out.push_str(&format!(
        "charging : {}   discharging: {}\n",
        p.charging, p.discharging
    ));
    out.push_str(&format!("percent  : {:.1}%\n", p.percent));
    out.push_str(&format!(
        "capacity : {} / {} mWh  (health {:.1}%)\n",
        p.remaining_mwh,
        p.full_mwh,
        power::health_percent(p.full_mwh, cfg.design_mwh)
    ));
    out.push_str(&format!("rate     : {:.2} W\n", p.watts()));
    match &g {
        Some(g) => out.push_str(&format!(
            "gpu      : {}C {}% {:.1}W\n",
            g.temp_c, g.util, g.power_w
        )),
        None => out.push_str("gpu      : n/a\n"),
    }

    let mut st = RuleState::default();
    let lang = Lang::from_code(&cfg.language);
    let alerts = rules::evaluate(&cfg, &p, g.as_ref(), &mut st, lang);
    out.push_str(&format!("language : {}\n", lang.code()));
    out.push_str(&format!("alerts   : {}\n", alerts.len()));
    for a in &alerts {
        out.push_str(&format!("  [{}] {} — {}\n", a.level.tag(), a.title, a.body));
    }

    store::append_csv(&p, &cfg);
    out.push_str("csv      : appended\n");

    print!("{out}");
    let _ = std::fs::write(store::data_dir().join("selftest.txt"), out);
}

// ---------------------------------------------------------------------------
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let once_mode = args.iter().any(|a| a == "--once");
    let no_autostart = args.iter().any(|a| a == "--no-autostart");
    let test_alert = args.iter().any(|a| a == "--test-alert");

    store::ensure_dirs();

    if once_mode {
        once();
        return;
    }

    if args.iter().any(|a| a == "--explain") {
        show_help();
        return;
    }

    let cfg = config::load(&store::config_path());

    // Notification plumbing: icon file + AUMID, once per process.
    let ico_in_data = store::data_dir().join("icon.ico");
    ui::write_ico(&ico_in_data);
    toast::init();
    toast::register(&ico_in_data);

    if test_alert {
        let t = Lang::from_code(&cfg.language).t();
        let result = toast::show(t.test_title, t.test_body);
        let msg = match &result {
            Ok(()) => "toast=ok".to_string(),
            Err(e) => format!("toast failed: {e}"),
        };
        store::event(Level::Info, "test", &msg);
        if let Err(e) = &result {
            eprintln!("{e}");
        }
        std::thread::sleep(Duration::from_secs(3));
        return;
    }

    unsafe {
        let name = ui::wide("BatteryGuard_SingleInstance_v1");
        let mtx = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if mtx == 0 || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
    }

    let icon = ui::make_icon(Level::Ok);
    let hwnd = unsafe { create_window() };
    if hwnd == 0 {
        return;
    }

    unsafe {
        TASKBAR_CREATED = RegisterWindowMessageW(ui::wide("TaskbarCreated").as_ptr());
    }

    let tray_ok = ui::tray_add(hwnd, icon, "Battery Guard");

    {
        let p0 = power::read();
        store::event(
            Level::Info,
            "start",
            &format!(
                "{}% {} health {:.1}% full {} mWh tray={} lang={}",
                p0.percent.round() as i32,
                if p0.ac { "AC" } else { "battery" },
                power::health_percent(p0.full_mwh, cfg.design_mwh),
                p0.full_mwh,
                if tray_ok { "ok" } else { "FAIL" },
                Lang::from_code(&cfg.language).code()
            ),
        );
    }

    let now = Instant::now();
    let app_state = App {
        cfg: cfg.clone(),
        st: RuleState::default(),
        hwnd,
        hicon: icon,
        gpu: None,
        snooze_until: None,
        last_balloon: now.checked_sub(Duration::from_secs(120)).unwrap_or(now),
        last_gpu: now,
        last_csv: now.checked_sub(Duration::from_secs(3600)).unwrap_or(now),
        icon_level: Level::Ok,
        promoted: false,
    };

    unsafe {
        APP = Box::into_raw(Box::new(app_state));
    }

    if !no_autostart {
        ensure_autostart();
    }

    unsafe {
        SetTimer(hwnd, 1, (cfg.poll_seconds() * 1000) as u32, None);
        app().tick();

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
