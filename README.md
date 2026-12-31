<p align="center">
  <img src="assets/header.png" alt="WinStats — A native Rust port of Stats for Windows 10" />
</p>

<p align="center">
  A lightweight, native Rust port of <a href="https://github.com/exelban/stats">exelban/stats</a> built for Windows 10.<br />
  Lives in the system tray — no taskbar clutter, no Electron, single 3.67 MB executable.
</p>

<p align="center">
  <img src="assets/wb_bar.png" width="680" alt="WinStats bar" />
</p>

<p align="center">
  <img src="assets/wb_preview.gif" width="440" alt="WinStats animated preview" />
</p>

## Modules

<table>
  <tr>
    <th align="center">CPU</th>
    <th align="center">RAM</th>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="assets/wb_cpu.png" width="300" alt="CPU popup" /></td>
    <td align="center" valign="top"><img src="assets/wb_ram.png" width="300" alt="RAM popup" /></td>
  </tr>
  <tr>
    <th align="center">GPU</th>
    <th align="center">Clock</th>
  </tr>
  <tr>
    <td align="center" valign="top"><img src="assets/wb_gpu.png" width="300" alt="GPU popup" /></td>
    <td align="center" valign="top"><img src="assets/wb_clock.png" width="300" alt="Clock popup" /></td>
  </tr>
</table>

## Features

- **CPU** — Real System / User / Idle breakdown (Win32 `GetSystemTimes`), dual-color donut gauge, 180-sample history chart, per-core bar chart, rolling 1m / 5m / 15m load averages, frequency, uptime, and top 8 processes.
- **GPU** — Adapter name, VRAM, driver version, live 3D engine utilization % and history chart.
- **RAM** — Usage donut with swap arc, stacked horizontal breakdown bar, memory pressure status, history chart, and top 8 processes.
- **Disk** — Total and per-drive capacity bars plus mirrored Write / Read activity chart.
- **Network** — Compact upload / download arrows in the bar, mirrored bandwidth chart, connectivity history grid with latency (`ms`), session totals, adapter name, and local IP.
- **Battery** — Auto-detected via Win32 `GetSystemPowerStatus` with charge state, battery graphic, history chart, and remaining time.
- **Clock / Calendar** — Live clock in the bar with a month calendar popup highlighting today, local time, and UTC.
- **System Tray** — Runs cleanly in the Windows 10 notification tray (`Show / Hide Bar` and `Quit WinStats`).
- **Dark & Light Themes** — Toggle modules, theme, and refresh rate in Settings (`%APPDATA%\winstats\config.json`).

## Notes & Limitations

- Thermal sensors (CPU/GPU temperatures) and fan RPM control on Windows require a kernel driver or admin privileges (such as LibreHardwareMonitor) and are intentionally left out of the non-admin v0.1 build.

## Build & Run

Requires [Rust](https://rustup.rs/) (stable MSVC toolchain on Windows).

```powershell
cargo build --release
.\target\release\winstats.exe
```

## Credits

Design language, layout constants, color palette, and module structure are directly inspired by and ported from [exelban/stats](https://github.com/exelban/stats) (MIT).
