use crate::rules::Level;
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO,
    NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIcon, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    SetForegroundWindow, TrackPopupMenu, HICON, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR,
    MF_STRING, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
};

pub const WM_TRAY: u32 = 0x8000 + 1;
pub const ICON_ID: u32 = 1;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_w(buf: &mut [u16], s: &str) {
    let v: Vec<u16> = s.encode_utf16().collect();
    let n = v.len().min(buf.len().saturating_sub(1));
    buf[..n].copy_from_slice(&v[..n]);
    if n < buf.len() {
        buf[n] = 0;
    }
}

// ---------------------------------------------------------------------------
// Icon: a filled circle drawn straight into a 32bpp BGRA buffer.
// ---------------------------------------------------------------------------
fn circle_bgra(size: usize, level: Level) -> Vec<u8> {
    let (r, g, b) = level.color();
    let mut px = vec![0u8; size * size * 4];
    let c = (size as f32 - 1.0) / 2.0;
    let radius = size as f32 * 0.42;

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let d = (dx * dx + dy * dy).sqrt();
            let a = if d <= radius - 0.8 {
                255.0
            } else if d >= radius + 0.8 {
                0.0
            } else {
                255.0 * (radius + 0.8 - d) / 1.6
            };
            let i = (y * size + x) * 4;
            px[i] = b;
            px[i + 1] = g;
            px[i + 2] = r;
            px[i + 3] = a as u8;
        }
    }
    px
}

pub fn make_icon(level: Level) -> HICON {
    const S: usize = 32;
    let xor = circle_bgra(S, level);
    let and_mask = vec![0u8; S * S / 8];

    unsafe {
        CreateIcon(
            0,
            S as i32,
            S as i32,
            1,
            32,
            and_mask.as_ptr(),
            xor.as_ptr(),
        )
    }
}

/// Writes a 32x32 .ico so the notification center and toast header have a
/// proper app icon (the AUMID registry entry points at this file).
pub fn write_ico(path: &std::path::Path) -> bool {
    const S: usize = 32;
    let px = circle_bgra(S, Level::Ok);
    let and_mask = vec![0u8; S * S / 8];
    let image_size = 40 + px.len() + and_mask.len();

    let mut b: Vec<u8> = Vec::with_capacity(22 + image_size);
    // ICONDIR
    b.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
    // ICONDIRENTRY
    b.extend_from_slice(&[S as u8, S as u8, 0, 0]);
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(&(image_size as u32).to_le_bytes());
    b.extend_from_slice(&22u32.to_le_bytes());
    // BITMAPINFOHEADER (height doubled: XOR + AND mask)
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&(S as i32).to_le_bytes());
    b.extend_from_slice(&((S * 2) as i32).to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&(px.len() as u32).to_le_bytes());
    b.extend_from_slice(&[0u8; 16]);
    // XOR bitmap, bottom-up
    for y in (0..S).rev() {
        b.extend_from_slice(&px[y * S * 4..(y + 1) * S * 4]);
    }
    b.extend_from_slice(&and_mask);

    std::fs::write(path, b).is_ok()
}

fn base_nid(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = ICON_ID;
    d
}

pub fn tray_add(hwnd: HWND, icon: HICON, tip: &str) -> bool {
    let mut d = base_nid(hwnd);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = icon;
    set_w(&mut d.szTip, tip);
    unsafe { Shell_NotifyIconW(NIM_ADD, &d) != 0 }
}

pub fn tray_remove(hwnd: HWND) {
    let d = base_nid(hwnd);
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &d);
    }
}

pub fn tray_set_icon(hwnd: HWND, icon: HICON) {
    let mut d = base_nid(hwnd);
    d.uFlags = NIF_ICON;
    d.hIcon = icon;
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &d);
    }
}

pub fn tray_set_tip(hwnd: HWND, tip: &str) {
    let mut d = base_nid(hwnd);
    d.uFlags = NIF_TIP;
    set_w(&mut d.szTip, tip);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &d);
    }
}

pub fn balloon(hwnd: HWND, title: &str, body: &str, level: Level) {
    let mut d = base_nid(hwnd);
    d.uFlags = NIF_INFO;
    set_w(&mut d.szInfoTitle, title);
    set_w(&mut d.szInfo, body);
    d.dwInfoFlags = match level {
        Level::Critical => NIIF_ERROR,
        Level::Warn => NIIF_WARNING,
        _ => NIIF_INFO,
    };
    d.Anonymous.uTimeout = 10_000;
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &d);
    }
}

// ---------------------------------------------------------------------------
// Menu helpers
// ---------------------------------------------------------------------------
pub fn new_menu() -> isize {
    unsafe { CreatePopupMenu() }
}

pub fn item(menu: isize, id: u32, text: &str) {
    let w = wide(text);
    unsafe {
        AppendMenuW(menu, MF_STRING, id as usize, w.as_ptr());
    }
}

pub fn item_disabled(menu: isize, text: &str) {
    let w = wide(text);
    unsafe {
        AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w.as_ptr());
    }
}

pub fn item_check(menu: isize, id: u32, text: &str, checked: bool) {
    let flags = if checked {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    };
    let w = wide(text);
    unsafe {
        AppendMenuW(menu, flags, id as usize, w.as_ptr());
    }
}

pub fn sep(menu: isize) {
    unsafe {
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    }
}

pub fn submenu(menu: isize, text: &str) -> isize {
    let sub = new_menu();
    let w = wide(text);
    unsafe {
        AppendMenuW(menu, MF_POPUP, sub as usize, w.as_ptr());
    }
    sub
}

/// Shows the menu at the cursor and returns the chosen id (0 = cancelled).
pub fn popup(menu: isize, hwnd: HWND) -> u32 {
    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let r = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        // Required, otherwise the menu can stay stuck on screen.
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
            hwnd,
            windows_sys::Win32::UI::WindowsAndMessaging::WM_NULL,
            0,
            0,
        );
        DestroyMenu(menu);
        r as u32
    }
}

pub fn drop_icon(icon: HICON) {
    if icon != 0 {
        unsafe {
            DestroyIcon(icon);
        }
    }
}

// ---------------------------------------------------------------------------
// Tray icon promotion
//
// Windows 11 keeps every new icon in the overflow flyout and stores that
// choice in HKCU\Control Panel\NotifyIconSettings\<hash>\IsPromoted. Setting
// it to 1 (plus a settings broadcast) puts the icon next to the clock.
// ---------------------------------------------------------------------------
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetKeyValueW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_SZ,
};

const ERROR_NO_MORE_ITEMS: u32 = 259;

pub fn promote_tray(exe: &std::path::Path) -> bool {
    let want = exe.to_string_lossy().to_string();
    let root_txt = wide(r"Control Panel\NotifyIconSettings");
    let mut root: HKEY = 0;

    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, root_txt.as_ptr(), 0, KEY_READ, &mut root) != 0 {
            return false;
        }

        let mut found = false;
        let mut idx: u32 = 0;
        loop {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            let rc = RegEnumKeyExW(
                root,
                idx,
                name.as_mut_ptr(),
                &mut len,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if rc == ERROR_NO_MORE_ITEMS {
                break;
            }
            if rc != 0 {
                idx += 1;
                continue;
            }
            name[len as usize] = 0;

            let mut sub: HKEY = 0;
            if RegOpenKeyExW(root, name.as_ptr(), 0, KEY_READ | KEY_WRITE, &mut sub) == 0 {
                let val_name = wide("ExecutablePath");
                let mut buf = [0u16; 1024];
                let mut size = (buf.len() * 2) as u32;
                let mut ty: u32 = 0;
                let ok = RegQueryValueExW(
                    sub,
                    val_name.as_ptr(),
                    std::ptr::null(),
                    &mut ty,
                    buf.as_mut_ptr() as *mut u8,
                    &mut size,
                ) == 0
                    && ty == REG_SZ;

                if ok {
                    let n = (size as usize / 2).saturating_sub(1);
                    let got = String::from_utf16_lossy(&buf[..n]);
                    if got.eq_ignore_ascii_case(&want) {
                        let one: u32 = 1;
                        let vn = wide("IsPromoted");
                        RegSetKeyValueW(
                            sub,
                            std::ptr::null(),
                            vn.as_ptr(),
                            REG_DWORD,
                            &one as *const u32 as *const _,
                            4,
                        );
                        found = true;
                    }
                }
                RegCloseKey(sub);
                if found {
                    break;
                }
            }
            idx += 1;
        }
        RegCloseKey(root);

        if found {
            // Ask the shell to re-read tray settings without a restart.
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
            };
            let param = wide("TraySettings");
            let mut res: usize = 0;
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                param.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                1000,
                &mut res,
            );
        }
        found
    }
}
