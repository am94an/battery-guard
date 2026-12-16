use windows_sys::Win32::System::Power::{
    CallNtPowerInformation, SystemBatteryState, SYSTEM_BATTERY_STATE,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Power {
    pub ac: bool,
    pub present: bool,
    pub charging: bool,
    pub discharging: bool,
    pub full_mwh: u32,
    pub remaining_mwh: u32,
    pub rate_mw: u32,
    pub percent: f32,
}

impl Power {
    pub fn watts(&self) -> f32 {
        self.rate_mw as f32 / 1000.0
    }
}

/// Reads the ACPI battery state directly through powrprof.
/// No WMI, no COM, no allocations - safe to call every few seconds.
pub fn read() -> Power {
    unsafe {
        let mut st: SYSTEM_BATTERY_STATE = std::mem::zeroed();
        let status = CallNtPowerInformation(
            SystemBatteryState,
            std::ptr::null(),
            0,
            &mut st as *mut _ as *mut std::ffi::c_void,
            std::mem::size_of::<SYSTEM_BATTERY_STATE>() as u32,
        );
        if status != 0 {
            return Power::default();
        }
        let percent = if st.MaxCapacity > 0 {
            100.0 * st.RemainingCapacity as f32 / st.MaxCapacity as f32
        } else {
            0.0
        };
        Power {
            ac: st.AcOnLine != 0,
            present: st.BatteryPresent != 0,
            charging: st.Charging != 0,
            discharging: st.Discharging != 0,
            full_mwh: st.MaxCapacity,
            remaining_mwh: st.RemainingCapacity,
            rate_mw: st.Rate,
            percent,
        }
    }
}

pub fn health_percent(full_mwh: u32, design_mwh: u32) -> f32 {
    if design_mwh == 0 {
        0.0
    } else {
        100.0 * full_mwh as f32 / design_mwh as f32
    }
}
