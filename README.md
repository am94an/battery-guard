# Battery Guard

A small tray app for Windows that keeps an eye on your laptop battery and
warns you about the habits that wear it out: leaving it at 100% for hours,
deep discharges, heavy loads on battery, and a hot GPU while charging.

![The six things it watches](docs/screenshots/rules.png)

- Single exe, roughly 450 KB. No Electron, no WebView, no background service.
- About 1.5 MB of private memory; it polls every 15 seconds, so CPU use is
  effectively zero.
- Full English/Arabic UI — tray menu, alerts, and tooltip — switchable at
  any time from the tray menu.
- Alerts are real Windows toasts. They stay in the Notification Center after
  the banner goes away.
- Battery samples are logged to a CSV file with the same columns as the
  MSI Center battery log, so existing analysis scripts keep working.

## What it alerts on

Defaults below; every threshold is configurable (see
[Configuration](#configuration)).

| Condition | Alert |
|---|---|
| Battery at or below 25% while unplugged | "Plug in" |
| Plugged in at 98% or above for 45+ minutes | "Battery at 100%" — unplug |
| Charge above your cap (60% by default) while plugged in | "Charge cap is off" |
| A session drops to 10% or below | "Deep discharge" (once a day) |
| Drawing 30 W+ from the battery for 5+ minutes | "Heavy load on battery" |
| GPU at 80°C+ for 20+ minutes while charging | "GPU is heating the battery" |

The tray icon takes the colour of the worst active condition: green = fine,
amber = keep an eye on it, red = do something now.

## Running it

Build it (see [Building from source](#building-from-source)) and put the exe
wherever you like, for example `%LOCALAPPDATA%\BatteryGuard\battery_guard.exe`.
The first run registers itself under the `HKCU\...\Run` key so it starts with
Windows; turn that off from the tray menu if you don't want it.

![Battery health explainer](docs/screenshots/intro.png)

A few command line switches:

```
battery_guard.exe --once        quick self-test, writes selftest.txt
battery_guard.exe --test-alert  send a test toast notification
battery_guard.exe --explain     open the built-in explainer page
```

`--once` prints the current charge, full-charge capacity, health percentage,
GPU temperature, active language, and any alerts that would fire right now.

## Tray menu

Right-click the icon:

- **How it works** — a short animated explainer (embedded in the exe).
- **Snooze 1 hour** — silences alerts for an hour; the icon still changes.
- **Reload settings** — re-reads `config.toml` after you edit it.
- **Battery report** — runs `powercfg /batteryreport` and opens the result.
- **Open data folder** / **Open settings**
- **Language** — English / العربية, saved to `config.toml`.
- **Start with Windows** — autostart toggle.
- **Pin icon next to clock** — promotes the icon out of the overflow flyout.
- **Exit**

## Notifications

Alerts go out through `Windows.UI.Notifications` as toasts, not tray balloons.
The app registers an AppUserModelId (`BatteryGuard`) with its own `icon.ico`,
so notifications show up under that name in
Settings → System → Notifications and stay in the Notification Center.
If a toast ever fails, the app falls back to a balloon and logs the reason
to `events.log`.

## Configuration

Settings live in `%LOCALAPPDATA%\BatteryGuard\config.toml` and are created
with defaults (and comments) on first run.

| Key | Default | Meaning |
|---|---|---|
| `language` | `ar` | UI language: `ar` or `en` |
| `design_mwh` | 52007 | Design capacity in mWh (from your battery report) |
| `cap_percent` | 60 | Expected charge limit (e.g. MSI "Best for Battery") |
| `low_battery` | 25 | Alert at or below this % on battery |
| `high_soc` | 98 | "Full charge" threshold |
| `high_soc_minutes` | 45 | Minutes at/above `high_soc` before alerting |
| `hot_gpu_c` | 80 | GPU temperature threshold while charging |
| `hot_minutes` | 20 | Minutes above `hot_gpu_c` before alerting |
| `heavy_watts` | 30 | Battery draw (W) considered a heavy load |
| `deep_discharge` | 10 | Session minimum (%) that counts as a deep discharge |
| `poll_seconds` | 15 | How often battery state is read |
| `gpu_poll_seconds` | 60 | How often the GPU is read (only while charging) |
| `sample_seconds` | 300 | How often a CSV sample is written |
| `cooldown_minutes` | 5 | Minimum gap between repeats of the same alert |

Set `design_mwh` and `cap_percent` to your machine: `design_mwh` is printed
in the `powercfg /batteryreport` output, and `cap_percent` should match the
charge limit you configured in your vendor tool (60% "Best for Battery" on
MSI laptops, for example).

## Data files

Everything lives in `%LOCALAPPDATA%\BatteryGuard\`:

```
config.toml            settings
events.log             alert history
selftest.txt           output of --once
icon.ico               notification icon
battery-report.html    last powercfg battery report
logs\
    YYYYMM_log.csv     monthly samples, MSI column layout:
                       LogTime,DesignCapacity,FullChargedCapacity,AC/DC,LifePercent
```

## Building from source

Requires a stable Rust toolchain on Windows 10/11.

```powershell
git clone https://github.com/am94an/battery-guard.git
cd battery-guard
cargo build --release
```

Output: `target\release\battery_guard.exe`

Dependencies are deliberately boring: `windows-sys` for Win32 (tray,
registry, power) and the `windows` crate for WinRT toasts, plus `serde` /
`toml` for the config file. Battery state is read with
`CallNtPowerInformation` rather than WMI, which keeps the polling overhead
at nothing.

## Uninstall

1. Right-click the tray icon → Exit.
2. Remove the autostart entry:

   ```powershell
   Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name BatteryGuard
   ```

3. Delete `%LOCALAPPDATA%\BatteryGuard`.

## License

MIT — see [LICENSE](LICENSE).
