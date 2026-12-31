<p align="center">
  <img src="assets/header.png" alt="WinStats" />
</p>

<p align="center">
  A native Rust port of <a href="https://github.com/exelban/stats">exelban/stats</a> for Windows 10.<br />
  Runs in the system tray as a single 3.67 MB binary with no Electron or extra runtime.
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

## What it shows

The bar sits on your desktop (draggable by the grip on the left) and stays out of your taskbar. Left-click the tray icon to hide or show it, or right-click to quit.

Click any module to open its popup:

- CPU shows real System, User, and Idle splits from Win32 `GetSystemTimes`, a 180-sample history graph, per-core bars, rolling 1m/5m/15m load averages, frequency, uptime, and the top 8 processes.
- GPU shows your adapter name, VRAM, driver version, and live 3D load history.
- RAM shows a donut with swap arc, a stacked usage bar, memory pressure, history, and the top 8 memory-hungry processes.
- Disk shows total and per-drive usage bars along with a mirrored write/read activity chart.
- Network shows upload/download speeds in the bar, a mirrored bandwidth chart, connectivity history squares with latency in ms, session totals, adapter name, and local IP.
- Battery detects laptop power automatically using Win32 `GetSystemPowerStatus` and shows charge state, level history, and remaining time.
- Clock shows the current time and date in the bar and opens a month calendar with today circled, local time, and UTC.

Settings live behind the sliders button on the bar and save to `%APPDATA%\winstats\config.json`. You can toggle individual modules, switch between dark and light themes, and adjust the refresh rate.

## Limits

CPU/GPU temperatures and fan control on Windows need admin access or a kernel driver (like LibreHardwareMonitor), so v0.1 skips them to stay lightweight and run without elevation.

## Build it yourself

You need [Rust](https://rustup.rs/) with the MSVC toolchain on Windows.

```powershell
cargo build --release
.\target\release\winstats.exe
```

## Credits

The layout, colors, and module design come straight from [exelban/stats](https://github.com/exelban/stats) (MIT).
