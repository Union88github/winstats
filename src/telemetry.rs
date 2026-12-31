use std::collections::VecDeque;
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

use crate::constants::{CONNECTIVITY_HISTORY_CAP, DEFAULT_PROCESSES_COUNT, POPUP_HISTORY_CAP};

#[derive(Debug, Clone)]
pub struct ProcessEntry {
    pub name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct DiskEntry {
    pub name: String,
    pub mount: String,
    pub used_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LocalDateTime {
    pub year: i32,
    pub month: u32,  // 1..=12
    pub day: u32,    // 1..=31
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

#[derive(Debug, Clone, Default)]
pub struct TelemetrySnapshot {
    // CPU
    pub cpu_total: f32,
    pub cpu_system: f32,
    pub cpu_user: f32,
    pub cpu_idle: f32,
    pub cpu_cores: Vec<f32>,
    pub cpu_brand: String,
    pub cpu_freq_mhz: u64,
    pub cpu_load_1m: f32,
    pub cpu_load_5m: f32,
    pub cpu_load_15m: f32,
    pub cpu_history: VecDeque<f32>,
    pub uptime_secs: u64,
    pub top_cpu_processes: Vec<ProcessEntry>,

    // GPU
    pub gpu_name: String,
    pub gpu_vram_bytes: u64,
    pub gpu_driver: String,
    pub gpu_usage: f32,
    pub gpu_history: VecDeque<f32>,

    // RAM
    pub ram_used_bytes: u64,
    pub ram_total_bytes: u64,
    pub ram_available_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
    pub ram_history: VecDeque<f32>,
    pub top_ram_processes: Vec<ProcessEntry>,

    // Disk
    pub disks: Vec<DiskEntry>,
    pub disk_used_total: u64,
    pub disk_capacity_total: u64,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    pub disk_read_history: VecDeque<f32>,
    pub disk_write_history: VecDeque<f32>,

    // Network
    pub net_down_bps: f64,
    pub net_up_bps: f64,
    pub net_total_rx: u64,
    pub net_total_tx: u64,
    pub net_interface: String,
    pub net_local_ip: String,
    pub net_online: bool,
    pub net_latency_ms: Option<u32>,
    pub net_connectivity_history: VecDeque<bool>,
    pub net_down_history: VecDeque<f32>,
    pub net_up_history: VecDeque<f32>,

    // Battery
    pub battery_present: bool,
    pub battery_percent: u8,
    pub battery_charging: bool,
    pub battery_ac_online: bool,
    pub battery_remaining_secs: Option<u32>,
    pub battery_history: VecDeque<f32>,

    // Clock
    pub local_time: LocalDateTime,
    pub utc_time: LocalDateTime,

    // Meta
    pub os_name: String,
    pub host_name: String,
}

impl TelemetrySnapshot {
    pub fn ram_fraction(&self) -> f32 {
        if self.ram_total_bytes == 0 {
            0.0
        } else {
            (self.ram_used_bytes as f32 / self.ram_total_bytes as f32).clamp(0.0, 1.0)
        }
    }

    pub fn disk_fraction(&self) -> f32 {
        if self.disk_capacity_total == 0 {
            0.0
        } else {
            (self.disk_used_total as f32 / self.disk_capacity_total as f32).clamp(0.0, 1.0)
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    fn as_u64(self) -> u64 {
        ((self.high as u64) << 32) | (self.low as u64)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SystemTimeWin {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[repr(C)]
struct SystemPowerStatus {
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
    system_status_flag: u8,
    battery_life_time: u32,
    battery_full_life_time: u32,
}

#[cfg(target_os = "windows")]
extern "system" {
    fn GetSystemPowerStatus(lp_system_power_status: *mut SystemPowerStatus) -> i32;
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GetLocalTime(st: *mut SystemTimeWin);
    fn GetSystemTime(st: *mut SystemTimeWin);
}

#[cfg(target_os = "windows")]
pub fn get_local_and_utc_time() -> (LocalDateTime, LocalDateTime) {
    let mut loc = SystemTimeWin::default();
    let mut utc = SystemTimeWin::default();
    unsafe {
        GetLocalTime(&mut loc);
        GetSystemTime(&mut utc);
    }
    let to_dt = |s: SystemTimeWin| LocalDateTime {
        year: s.year as i32,
        month: s.month as u32,
        day: s.day as u32,
        hour: s.hour as u32,
        minute: s.minute as u32,
        second: s.second as u32,
    };
    (to_dt(loc), to_dt(utc))
}

#[cfg(not(target_os = "windows"))]
pub fn get_local_and_utc_time() -> (LocalDateTime, LocalDateTime) {
    let d = LocalDateTime::default();
    (d, d)
}

fn read_cpu_times_raw() -> Option<(u64, u64, u64)> {
    #[cfg(target_os = "windows")]
    unsafe {
        let mut idle = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0 {
            return Some((idle.as_u64(), kernel.as_u64(), user.as_u64()));
        }
    }
    None
}

fn read_battery() -> (bool, u8, bool, bool, Option<u32>) {
    #[cfg(target_os = "windows")]
    unsafe {
        let mut sps = SystemPowerStatus {
            ac_line_status: 255,
            battery_flag: 255,
            battery_life_percent: 255,
            system_status_flag: 0,
            battery_life_time: u32::MAX,
            battery_full_life_time: u32::MAX,
        };
        if GetSystemPowerStatus(&mut sps) != 0 {
            let no_battery = (sps.battery_flag & 128) != 0 || sps.battery_life_percent == 255;
            if no_battery {
                return (false, 100, false, sps.ac_line_status == 1, None);
            }
            let ac = sps.ac_line_status == 1;
            let charging = (sps.battery_flag & 8) != 0;
            let rem = if sps.battery_life_time != u32::MAX && sps.battery_life_time > 0 {
                Some(sps.battery_life_time)
            } else {
                None
            };
            return (true, sps.battery_life_percent.min(100), charging, ac, rem);
        }
    }
    (false, 100, false, true, None)
}

fn detect_local_ip() -> String {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return "—".into();
    };
    if sock.connect("8.8.8.8:80").is_err() {
        return "—".into();
    }
    sock.local_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "—".into())
}

fn probe_gpu_static() -> (String, u64, String) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-Command",
                "$g = Get-CimInstance Win32_VideoController | Select-Object -First 1; if ($g) { \"$($g.Name)|$($g.AdapterRAM)|$($g.DriverVersion)\" }",
            ])
            .output();
        if let Ok(o) = out {
            let line = String::from_utf8_lossy(&o.stdout).trim().to_string();
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() == 3 {
                let name = parts[0].replace("(R)", "").replace("(TM)", "").trim().to_string();
                let vram = parts[1].trim().parse::<u64>().unwrap_or(0);
                let drv = parts[2].trim().to_string();
                return (name, vram, drv);
            }
        }
    }
    ("Graphics Adapter".into(), 0, "—".into())
}

fn probe_gpu_usage() -> Option<f32> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-Command",
                "$s = (Get-Counter '\\GPU Engine(*engtype_3D)\\Utilization Percentage' -ErrorAction SilentlyContinue).CounterSamples | Measure-Object -Property CookedValue -Sum; if ($s -and $null -ne $s.Sum) { [Math]::Round($s.Sum, 1) } else { 0 }",
            ])
            .output();
        if let Ok(o) = out {
            let txt = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if let Ok(val) = txt.parse::<f32>() {
                return Some((val / 100.0).clamp(0.0, 1.0));
            }
        }
    }
    None
}

fn probe_connectivity() -> (bool, Option<u32>) {
    let addr: SocketAddr = "1.1.1.1:53".parse().unwrap();
    let start = Instant::now();
    match TcpStream::connect_timeout(&addr, Duration::from_millis(800)) {
        Ok(_) => (true, Some(start.elapsed().as_millis() as u32)),
        Err(_) => (false, None),
    }
}

fn push_ring<T>(buf: &mut VecDeque<T>, val: T, cap: usize) {
    if buf.len() >= cap {
        buf.pop_front();
    }
    buf.push_back(val);
}

pub struct TelemetryReader {
    data: Arc<Mutex<TelemetrySnapshot>>,
    running: Arc<AtomicBool>,
    refresh_ms: Arc<Mutex<u64>>,
}

impl TelemetryReader {
    pub fn start(initial_refresh_ms: u64) -> Self {
        let mut init = TelemetrySnapshot::default();
        for _ in 0..POPUP_HISTORY_CAP {
            init.cpu_history.push_back(0.0);
            init.gpu_history.push_back(0.0);
            init.ram_history.push_back(0.0);
            init.disk_read_history.push_back(0.0);
            init.disk_write_history.push_back(0.0);
            init.net_down_history.push_back(0.0);
            init.net_up_history.push_back(0.0);
            init.battery_history.push_back(0.0);
        }
        init.gpu_name = "Detecting GPU...".into();
        let (loc, utc) = get_local_and_utc_time();
        init.local_time = loc;
        init.utc_time = utc;

        let data = Arc::new(Mutex::new(init));
        let running = Arc::new(AtomicBool::new(true));
        let refresh_ms = Arc::new(Mutex::new(initial_refresh_ms.clamp(250, 5000)));

        // Slow background connectivity worker (3s, zero PowerShell overhead)
        let data_net = Arc::clone(&data);
        let running_net = Arc::clone(&running);
        thread::Builder::new()
            .name("winstats-net".into())
            .spawn(move || {
                while running_net.load(Ordering::Relaxed) {
                    let (online, latency) = probe_connectivity();
                    if let Ok(mut s) = data_net.lock() {
                        s.net_online = online;
                        s.net_latency_ms = latency;
                        push_ring(&mut s.net_connectivity_history, online, CONNECTIVITY_HISTORY_CAP);
                    }
                    thread::sleep(Duration::from_millis(3000));
                }
            })
            .ok();

        // Low-frequency GPU worker (6s so PowerShell Get-Counter doesn't spike CPU)
        let data_gpu = Arc::clone(&data);
        let running_gpu = Arc::clone(&running);
        thread::Builder::new()
            .name("winstats-gpu".into())
            .spawn(move || {
                let (g_name, g_vram, g_drv) = probe_gpu_static();
                if let Ok(mut s) = data_gpu.lock() {
                    s.gpu_name = g_name;
                    s.gpu_vram_bytes = g_vram;
                    s.gpu_driver = g_drv;
                }
                while running_gpu.load(Ordering::Relaxed) {
                    if let Some(u) = probe_gpu_usage() {
                        if let Ok(mut s) = data_gpu.lock() {
                            s.gpu_usage = u;
                            push_ring(&mut s.gpu_history, u, POPUP_HISTORY_CAP);
                        }
                    }
                    thread::sleep(Duration::from_millis(6000));
                }
            })
            .ok();

        // Main fast telemetry reader
        let data_bg = Arc::clone(&data);
        let running_bg = Arc::clone(&running);
        let refresh_bg = Arc::clone(&refresh_ms);

        thread::Builder::new()
            .name("winstats-reader".into())
            .spawn(move || {
                let mut sys = System::new_all();
                let mut disks = Disks::new_with_refreshed_list();
                let mut networks = Networks::new_with_refreshed_list();
                let os_name = System::long_os_version().unwrap_or_else(|| "Windows".into());
                let host_name = System::host_name().unwrap_or_else(|| "PC".into());
                let cpu_brand = sys
                    .cpus()
                    .first()
                    .map(|c| c.brand().trim().to_string())
                    .unwrap_or_else(|| "Unknown CPU".into());

                let mut last_tick = Instant::now();
                let mut prev_rx: u64 = networks.iter().map(|(_, n)| n.total_received()).sum();
                let mut prev_tx: u64 = networks.iter().map(|(_, n)| n.total_transmitted()).sum();
                let mut prev_cpu_raw = read_cpu_times_raw();
                let mut total_rx_session: u64 = 0;
                let mut total_tx_session: u64 = 0;
                let mut load_1m = 0.0_f32;
                let mut load_5m = 0.0_f32;
                let mut load_15m = 0.0_f32;
                let mut first_load = true;

                thread::sleep(Duration::from_millis(250));

                while running_bg.load(Ordering::Relaxed) {
                    let now = Instant::now();
                    let dt = now.duration_since(last_tick).as_secs_f64().max(0.1);
                    last_tick = now;

                    sys.refresh_cpu_all();
                    sys.refresh_memory();
                    sys.refresh_processes(ProcessesToUpdate::All, true);
                    disks.refresh(true);
                    networks.refresh(true);

                    let cpu_total = (sys.global_cpu_usage() / 100.0).clamp(0.0, 1.0);
                    let mut cpu_system = cpu_total * 0.35;
                    let mut cpu_user = cpu_total * 0.65;
                    let mut cpu_idle = (1.0 - cpu_total).max(0.0);

                    if let (Some((pi, pk, pu)), Some((ci, ck, cu))) = (prev_cpu_raw, read_cpu_times_raw()) {
                        let di = ci.saturating_sub(pi) as f64;
                        let dk = ck.saturating_sub(pk) as f64;
                        let du = cu.saturating_sub(pu) as f64;
                        let total = (dk + du).max(1.0);
                        let sys_t = (dk - di).max(0.0);
                        cpu_system = (sys_t / total) as f32;
                        cpu_user = (du / total) as f32;
                        cpu_idle = (di / total) as f32;
                        prev_cpu_raw = Some((ci, ck, cu));
                    }

                    let cpu_cores: Vec<f32> = sys
                        .cpus()
                        .iter()
                        .map(|c| (c.cpu_usage() / 100.0).clamp(0.0, 1.0))
                        .collect();
                    let core_count = cpu_cores.len().max(1) as f32;
                    let cpu_freq_mhz = sys.cpus().first().map(|c| c.frequency()).unwrap_or(0);

                    // Rolling EWMA load averages scaled by core count (like Unix loadavg)
                    let inst_load = cpu_total * core_count;
                    if first_load {
                        load_1m = inst_load;
                        load_5m = inst_load;
                        load_15m = inst_load;
                        first_load = false;
                    } else {
                        let a1 = 1.0 - (-dt / 60.0).exp() as f32;
                        let a5 = 1.0 - (-dt / 300.0).exp() as f32;
                        let a15 = 1.0 - (-dt / 900.0).exp() as f32;
                        load_1m += a1 * (inst_load - load_1m);
                        load_5m += a5 * (inst_load - load_5m);
                        load_15m += a15 * (inst_load - load_15m);
                    }

                    let ram_used = sys.used_memory();
                    let ram_total = sys.total_memory();
                    let ram_available = sys.available_memory();
                    let swap_used = sys.used_swap();
                    let swap_total = sys.total_swap();

                    let mut disk_entries = Vec::new();
                    let mut disk_used_total = 0u64;
                    let mut disk_capacity_total = 0u64;
                    let mut disk_read_bytes = 0u64;
                    let mut disk_write_bytes = 0u64;

                    for d in disks.iter() {
                        let total = d.total_space();
                        if total == 0 {
                            continue;
                        }
                        let avail = d.available_space();
                        let used = total.saturating_sub(avail);
                        disk_used_total = disk_used_total.saturating_add(used);
                        disk_capacity_total = disk_capacity_total.saturating_add(total);
                        let usage = d.usage();
                        disk_read_bytes = disk_read_bytes.saturating_add(usage.read_bytes);
                        disk_write_bytes = disk_write_bytes.saturating_add(usage.written_bytes);

                        let mount = d.mount_point().to_string_lossy().to_string();
                        let name = d.name().to_string_lossy().trim().to_string();
                        disk_entries.push(DiskEntry {
                            name: if name.is_empty() { mount.clone() } else { name },
                            mount,
                            used_bytes: used,
                            total_bytes: total,
                        });
                    }
                    disk_entries.sort_by(|a, b| a.mount.cmp(&b.mount));

                    let disk_read_bps = disk_read_bytes as f64 / dt;
                    let disk_write_bps = disk_write_bytes as f64 / dt;

                    let mut cur_rx = 0u64;
                    let mut cur_tx = 0u64;
                    let mut busiest_iface = String::new();
                    let mut busiest_bytes = 0u64;
                    for (name, net) in networks.iter() {
                        cur_rx = cur_rx.saturating_add(net.total_received());
                        cur_tx = cur_tx.saturating_add(net.total_transmitted());
                        let combined = net.received().saturating_add(net.transmitted());
                        if combined >= busiest_bytes {
                            busiest_bytes = combined;
                            busiest_iface = name.to_string();
                        }
                    }
                    let delta_rx = cur_rx.saturating_sub(prev_rx);
                    let delta_tx = cur_tx.saturating_sub(prev_tx);
                    prev_rx = cur_rx;
                    prev_tx = cur_tx;
                    total_rx_session = total_rx_session.saturating_add(delta_rx);
                    total_tx_session = total_tx_session.saturating_add(delta_tx);

                    let net_down_bps = delta_rx as f64 / dt;
                    let net_up_bps = delta_tx as f64 / dt;

                    let mut procs: Vec<ProcessEntry> = sys
                        .processes()
                        .values()
                        .map(|p| ProcessEntry {
                            name: p.name().to_string_lossy().to_string(),
                            cpu_percent: (p.cpu_usage() / core_count).clamp(0.0, 100.0),
                            memory_bytes: p.memory(),
                        })
                        .collect();

                    procs.sort_by(|a, b| {
                        b.cpu_percent
                            .partial_cmp(&a.cpu_percent)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    let top_cpu_processes = procs
                        .iter()
                        .take(DEFAULT_PROCESSES_COUNT)
                        .cloned()
                        .collect();

                    procs.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes));
                    let top_ram_processes = procs
                        .into_iter()
                        .take(DEFAULT_PROCESSES_COUNT)
                        .collect();

                    let (local_time, utc_time) = get_local_and_utc_time();
                    let (bp, pct, chg, ac, rem) = read_battery();

                    if let Ok(mut snap) = data_bg.lock() {
                        snap.cpu_total = cpu_total;
                        snap.cpu_system = cpu_system;
                        snap.cpu_user = cpu_user;
                        snap.cpu_idle = cpu_idle;
                        snap.cpu_cores = cpu_cores;
                        snap.cpu_brand = cpu_brand.clone();
                        snap.cpu_freq_mhz = cpu_freq_mhz;
                        snap.cpu_load_1m = load_1m;
                        snap.cpu_load_5m = load_5m;
                        snap.cpu_load_15m = load_15m;
                        snap.uptime_secs = System::uptime();
                        snap.top_cpu_processes = top_cpu_processes;
                        push_ring(&mut snap.cpu_history, cpu_total, POPUP_HISTORY_CAP);

                        snap.ram_used_bytes = ram_used;
                        snap.ram_total_bytes = ram_total;
                        snap.ram_available_bytes = ram_available;
                        snap.swap_used_bytes = swap_used;
                        snap.swap_total_bytes = swap_total;
                        let ram_frac = snap.ram_fraction();
                        snap.top_ram_processes = top_ram_processes;
                        push_ring(&mut snap.ram_history, ram_frac, POPUP_HISTORY_CAP);

                        snap.disks = disk_entries;
                        snap.disk_used_total = disk_used_total;
                        snap.disk_capacity_total = disk_capacity_total;
                        snap.disk_read_bps = disk_read_bps;
                        snap.disk_write_bps = disk_write_bps;
                        push_ring(&mut snap.disk_read_history, disk_read_bps as f32, POPUP_HISTORY_CAP);
                        push_ring(&mut snap.disk_write_history, disk_write_bps as f32, POPUP_HISTORY_CAP);

                        snap.net_down_bps = net_down_bps;
                        snap.net_up_bps = net_up_bps;
                        snap.net_total_rx = total_rx_session;
                        snap.net_total_tx = total_tx_session;
                        if !busiest_iface.is_empty() {
                            snap.net_interface = busiest_iface;
                        }
                        if snap.net_local_ip.is_empty() || snap.net_local_ip == "—" {
                            snap.net_local_ip = detect_local_ip();
                        }
                        push_ring(&mut snap.net_down_history, net_down_bps as f32, POPUP_HISTORY_CAP);
                        push_ring(&mut snap.net_up_history, net_up_bps as f32, POPUP_HISTORY_CAP);

                        snap.battery_present = bp;
                        snap.battery_percent = pct;
                        snap.battery_charging = chg;
                        snap.battery_ac_online = ac;
                        snap.battery_remaining_secs = rem;
                        push_ring(&mut snap.battery_history, (pct as f32 / 100.0).clamp(0.0, 1.0), POPUP_HISTORY_CAP);

                        snap.local_time = local_time;
                        snap.utc_time = utc_time;
                        snap.os_name = os_name.clone();
                        snap.host_name = host_name.clone();
                    }

                    let sleep_ms = *refresh_bg.lock().unwrap_or_else(|e| e.into_inner());
                    thread::sleep(Duration::from_millis(sleep_ms.clamp(250, 5000)));
                }
            })
            .expect("failed to spawn telemetry reader thread");

        Self {
            data,
            running,
            refresh_ms,
        }
    }

    pub fn snapshot(&self) -> TelemetrySnapshot {
        self.data.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn set_refresh_ms(&self, ms: u64) {
        if let Ok(mut r) = self.refresh_ms.lock() {
            *r = ms.clamp(250, 5000);
        }
    }
}

impl Drop for TelemetryReader {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;
    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub fn format_speed(bps: f64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    if bps >= GB {
        format!("{:.1} GB/s", bps / GB)
    } else if bps >= MB {
        format!("{:.1} MB/s", bps / MB)
    } else if bps >= KB {
        format!("{:.0} KB/s", bps / KB)
    } else {
        format!("{:.0} B/s", bps)
    }
}

pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    if days > 0 {
        format!("{}d {}h", days, hours)
    } else if hours > 0 {
        format!("{}h {}m", hours, mins)
    } else {
        format!("{}m", mins)
    }
}
