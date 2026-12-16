//! Real Windows toasts (Windows.UI.Notifications), not tray balloons.
//!
//! Balloons only live for a few seconds and never reach the Notification
//! Center. A toast with a registered AppUserModelID is persisted there, shows
//! in Settings > Notifications, and survives the process exiting.

use windows::core::HSTRING;
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};

pub const AUMID: &str = "BatteryGuard";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_sz(key: &str, name: &str, value: &str) {
    let k = wide(key);
    let n = wide(name);
    let v = wide(value);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            k.as_ptr(),
            n.as_ptr(),
            REG_SZ,
            v.as_ptr() as *const _,
            (v.len() * 2) as u32,
        );
    }
}

/// Registers the AppUserModelID so Windows accepts notifications from this
/// unpackaged exe and shows a proper name/icon in the Notification Center.
pub fn register(icon_path: &std::path::Path) {
    set_sz(
        r"Software\Classes\AppUserModelId\BatteryGuard",
        "DisplayName",
        "Battery Guard",
    );
    set_sz(
        r"Software\Classes\AppUserModelId\BatteryGuard",
        "IconUri",
        &icon_path.to_string_lossy(),
    );
}

pub fn init() {
    // WinRT rides on COM: the thread must have an initialized apartment before
    // the first toast. The GUI thread pumps messages, so STA is the right one.
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn show(title: &str, body: &str) -> Result<(), String> {
    let xml = format!(
        "<toast duration=\"long\"><visual><binding template=\"ToastGeneric\">\
         <text>{}</text><text>{}</text></binding></visual>\
         <audio src=\"ms-winsoundevent:Notification.Default\"/></toast>",
        esc(title),
        esc(body)
    );

    let doc = XmlDocument::new().map_err(|e| format!("xmldoc {e}"))?;
    doc.LoadXml(&HSTRING::from(xml))
        .map_err(|e| format!("loadxml {e}"))?;
    let toast =
        ToastNotification::CreateToastNotification(&doc).map_err(|e| format!("create {e}"))?;
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))
        .map_err(|e| format!("notifier {e}"))?;
    notifier.Show(&toast).map_err(|e| format!("show {e}"))
}
