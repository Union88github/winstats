use egui::{Align, Color32, Layout, RichText, Ui, Vec2};

use crate::constants::*;
use crate::telemetry::{format_bytes, format_speed, format_uptime, ProcessEntry, TelemetrySnapshot};
use crate::widgets::{
    draw_battery_graphic, draw_connectivity_grid, draw_cores_bar_chart, draw_donut_chart,
    draw_icon_close, draw_icon_pin, draw_mirrored_chart, draw_popup_line_chart, draw_stacked_bar,
};

#[derive(Default)]
pub struct PopupAction {
    pub close: bool,
    pub toggle_pin: bool,
}

fn clean_cpu_brand(raw: &str) -> String {
    let cleaned = raw
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("CPU", "")
        .replace("Processor", "");
    let base = cleaned.split('@').next().unwrap_or(&cleaned);
    let compact: Vec<&str> = base.split_whitespace().collect();
    let joined = compact.join(" ");
    if joined.is_empty() {
        "Processor".into()
    } else {
        joined
    }
}

pub fn render_popup(
    ui: &mut Ui,
    module: ModuleId,
    snap: &TelemetrySnapshot,
    pinned: bool,
    theme: &Theme,
) -> PopupAction {
    let mut action = PopupAction::default();

    let (header_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), POPUP_HEADER_HEIGHT), egui::Sense::hover());
    ui.painter().line_segment(
        [
            egui::pos2(header_rect.left() + 8.0, header_rect.bottom()),
            egui::pos2(header_rect.right() - 8.0, header_rect.bottom()),
        ],
        egui::Stroke::new(1.0_f32, theme.separator),
    );
    ui.painter().text(
        header_rect.center(),
        egui::Align2::CENTER_CENTER,
        module.title(),
        egui::FontId::proportional(14.0),
        theme.text_primary,
    );

    let pin_rect = egui::Rect::from_center_size(
        egui::pos2(header_rect.left() + 20.0, header_rect.center().y),
        Vec2::splat(24.0),
    );
    let pin_resp = ui.interact(pin_rect, ui.id().with("pin_btn"), egui::Sense::click());
    if pin_resp.hovered() {
        ui.painter().rect_filled(pin_rect, 4.0, theme.bg_hover);
    }
    draw_icon_pin(
        ui.painter(),
        pin_rect.center(),
        if pinned { SYSTEM_BLUE } else { theme.text_muted },
        pinned,
    );
    if pin_resp.on_hover_text(if pinned { "Unpin popup" } else { "Pin popup" }).clicked() {
        action.toggle_pin = true;
    }

    let close_rect = egui::Rect::from_center_size(
        egui::pos2(header_rect.right() - 20.0, header_rect.center().y),
        Vec2::splat(24.0),
    );
    let close_resp = ui.interact(close_rect, ui.id().with("close_btn"), egui::Sense::click());
    if close_resp.hovered() {
        ui.painter().rect_filled(close_rect, 4.0, theme.bg_hover);
    }
    draw_icon_close(ui.painter(), close_rect.center(), theme.text_secondary);
    if close_resp.clicked() {
        action.close = true;
    }

    egui::Frame::NONE
        .inner_margin(egui::Margin::same(POPUP_MARGIN as i8))
        .show(ui, |ui| {
            ui.set_width(POPUP_WIDTH);
            match module {
                ModuleId::Cpu => render_cpu_body(ui, snap, theme),
                ModuleId::Gpu => render_gpu_body(ui, snap, theme),
                ModuleId::Ram => render_ram_body(ui, snap, theme),
                ModuleId::Disk => render_disk_body(ui, snap, theme),
                ModuleId::Network => render_network_body(ui, snap, theme),
                ModuleId::Battery => render_battery_body(ui, snap, theme),
                ModuleId::Clock => render_clock_body(ui, snap, theme),
            }
        });

    action
}

fn section_header(ui: &mut Ui, title: &str, theme: &Theme) {
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), POPUP_SEPARATOR_HEIGHT),
        egui::Sense::hover(),
    );
    ui.painter().line_segment(
        [
            egui::pos2(rect.left(), rect.top() + 3.0),
            egui::pos2(rect.right(), rect.top() + 3.0),
        ],
        egui::Stroke::new(1.0_f32, theme.separator),
    );
    ui.painter().text(
        egui::pos2(rect.center().x, rect.center().y + 1.0),
        egui::Align2::CENTER_CENTER,
        title,
        egui::FontId::proportional(11.0),
        theme.text_muted,
    );
}

fn detail_row(ui: &mut Ui, swatch: Option<Color32>, label: &str, value: &str, theme: &Theme) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), POPUP_PROCESS_HEIGHT),
        egui::Sense::hover(),
    );
    let mut x = rect.left() + 4.0;
    if let Some(color) = swatch {
        let dot = egui::Rect::from_center_size(egui::pos2(x + 4.0, rect.center().y), Vec2::splat(7.0));
        ui.painter().rect_filled(dot, 2.0, color);
        x += 14.0;
    }
    ui.painter().text(
        egui::pos2(x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(11.5),
        theme.text_secondary,
    );
    ui.painter().text(
        egui::pos2(rect.right() - 4.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        value,
        egui::FontId::monospace(11.0),
        theme.text_primary,
    );
}

fn render_processes(ui: &mut Ui, procs: &[ProcessEntry], show_memory: bool, theme: &Theme) {
    section_header(ui, "Top processes", theme);
    if procs.is_empty() {
        ui.label(RichText::new("Collecting processes...").size(11.0).color(theme.text_muted));
        return;
    }
    for p in procs {
        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), POPUP_PROCESS_HEIGHT),
            egui::Sense::hover(),
        );
        if resp.hovered() {
            ui.painter().rect_filled(rect, 3.0, theme.bg_hover);
        }
        let max_chars = 24;
        let name = if p.name.chars().count() > max_chars {
            let cut: String = p.name.chars().take(max_chars - 1).collect();
            format!("{}…", cut)
        } else {
            p.name.clone()
        };
        ui.painter().text(
            egui::pos2(rect.left() + 6.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(11.0),
            theme.text_primary,
        );
        let val = if show_memory {
            format_bytes(p.memory_bytes)
        } else {
            format!("{:.1}%", p.cpu_percent)
        };
        ui.painter().text(
            egui::pos2(rect.right() - 6.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            val,
            egui::FontId::monospace(10.5),
            theme.text_secondary,
        );
    }
}

fn render_cpu_body(ui: &mut Ui, snap: &TelemetrySnapshot, theme: &Theme) {
    let (dash, _) = ui.allocate_exact_size(
        Vec2::new(POPUP_WIDTH, POPUP_DASHBOARD_HEIGHT - 8.0),
        egui::Sense::hover(),
    );
    let donut_center = egui::pos2(dash.left() + 56.0, dash.center().y);
    let pct_str = format!("{}%", (snap.cpu_total * 100.0).round() as u32);
    draw_donut_chart(
        ui.painter(),
        donut_center,
        40.0,
        10.0,
        &[(snap.cpu_system, SYSTEM_RED), (snap.cpu_user, SYSTEM_BLUE)],
        &pct_str,
        theme,
    );

    let info_rect = egui::Rect::from_min_max(
        egui::pos2(dash.left() + 114.0, dash.top() + 14.0),
        egui::pos2(dash.right() - 2.0, dash.bottom() - 10.0),
    );
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(info_rect), |ui| {
        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
            let brand = clean_cpu_brand(&snap.cpu_brand);
            ui.label(RichText::new(brand).size(10.5).color(theme.text_muted));
            ui.add_space(4.0);
            detail_row(ui, Some(SYSTEM_RED), "System", &format!("{}%", (snap.cpu_system * 100.0).round() as u32), theme);
            detail_row(ui, Some(SYSTEM_BLUE), "User", &format!("{}%", (snap.cpu_user * 100.0).round() as u32), theme);
            detail_row(ui, Some(LIGHT_GRAY), "Uptime", &format_uptime(snap.uptime_secs), theme);
        });
    });

    section_header(ui, "Usage history", theme);
    let (chart_rect, _) = ui.allocate_exact_size(
        Vec2::new(POPUP_WIDTH, POPUP_CHART_HEIGHT),
        egui::Sense::hover(),
    );
    draw_popup_line_chart(ui.painter(), chart_rect, &snap.cpu_history, SYSTEM_BLUE, theme);

    section_header(ui, "Cores", theme);
    let (cores_rect, _) = ui.allocate_exact_size(Vec2::new(POPUP_WIDTH, 42.0), egui::Sense::hover());
    draw_cores_bar_chart(ui.painter(), cores_rect, &snap.cpu_cores, theme);

    section_header(ui, "Average load", theme);
    let (avg_rect, _) = ui.allocate_exact_size(Vec2::new(POPUP_WIDTH, 38.0), egui::Sense::hover());
    let col_w = avg_rect.width() / 3.0;
    for (i, (label, val)) in [
        ("1 minute", snap.cpu_load_1m),
        ("5 minutes", snap.cpu_load_5m),
        ("15 minutes", snap.cpu_load_15m),
    ]
    .iter()
    .enumerate()
    {
        let cx = avg_rect.left() + col_w * (i as f32 + 0.5);
        ui.painter().text(
            egui::pos2(cx, avg_rect.top() + 10.0),
            egui::Align2::CENTER_CENTER,
            *label,
            egui::FontId::proportional(9.5),
            theme.text_muted,
        );
        ui.painter().text(
            egui::pos2(cx, avg_rect.top() + 26.0),
            egui::Align2::CENTER_CENTER,
            format!("{:.2}", val),
            egui::FontId::monospace(12.5),
            theme.text_primary,
        );
    }

    section_header(ui, "Details", theme);
    detail_row(ui, None, "Frequency", &if snap.cpu_freq_mhz > 0 { format!("{:.2} GHz", snap.cpu_freq_mhz as f64 / 1000.0) } else { "—".into() }, theme);
    detail_row(ui, Some(LIGHT_GRAY), "Idle", &format!("{:.1}%", (snap.cpu_idle * 100.0).max(0.0)), theme);
    detail_row(ui, None, "Logical cores", &format!("{}", snap.cpu_cores.len()), theme);

    render_processes(ui, &snap.top_cpu_processes, false, theme);
}

fn render_gpu_body(ui: &mut Ui, snap: &TelemetrySnapshot, theme: &Theme) {
    let (dash, _) = ui.allocate_exact_size(
        Vec2::new(POPUP_WIDTH, POPUP_DASHBOARD_HEIGHT - 8.0),
        egui::Sense::hover(),
    );
    let donut_center = egui::pos2(dash.left() + 56.0, dash.center().y);
    let pct_str = format!("{}%", (snap.gpu_usage * 100.0).round() as u32);
    let color = usage_color(snap.gpu_usage);
    draw_donut_chart(
        ui.painter(),
        donut_center,
        40.0,
        10.0,
        &[(snap.gpu_usage, color)],
        &pct_str,
        theme,
    );

    let info_rect = egui::Rect::from_min_max(
        egui::pos2(dash.left() + 114.0, dash.top() + 16.0),
        egui::pos2(dash.right() - 2.0, dash.bottom() - 10.0),
    );
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(info_rect), |ui| {
        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
            let name: String = snap.gpu_name.chars().take(24).collect();
            ui.label(RichText::new(name).size(10.5).color(theme.text_muted));
            ui.add_space(4.0);
            detail_row(ui, Some(color), "3D load", &pct_str, theme);
            detail_row(
                ui,
                Some(SYSTEM_TEAL),
                "VRAM",
                &if snap.gpu_vram_bytes > 0 { format_bytes(snap.gpu_vram_bytes) } else { "Shared".into() },
                theme,
            );
        });
    });

    section_header(ui, "Usage history", theme);
    let (chart_rect, _) = ui.allocate_exact_size(
        Vec2::new(POPUP_WIDTH, POPUP_CHART_HEIGHT),
        egui::Sense::hover(),
    );
    draw_popup_line_chart(ui.painter(), chart_rect, &snap.gpu_history, SYSTEM_TEAL, theme);

    section_header(ui, "Details", theme);
    detail_row(ui, None, "Adapter", &snap.gpu_name.chars().take(22).collect::<String>(), theme);
    detail_row(ui, None, "Driver", &snap.gpu_driver, theme);
    detail_row(
        ui,
        None,
        "Thermal sensors",
        "Requires admin",
        theme,
    );
}

fn render_ram_body(ui: &mut Ui, snap: &TelemetrySnapshot, theme: &Theme) {
    let frac = snap.ram_fraction();
    let pct_str = format!("{}%", (frac * 100.0).round() as u32);
    let swap_frac = if snap.swap_total_bytes > 0 {
        snap.swap_used_bytes as f32 / snap.swap_total_bytes as f32
    } else {
        0.0
    };

    let (dash, _) = ui.allocate_exact_size(
        Vec2::new(POPUP_WIDTH, POPUP_DASHBOARD_HEIGHT - 8.0),
        egui::Sense::hover(),
    );
    let donut_center = egui::pos2(dash.left() + 56.0, dash.center().y);
    draw_donut_chart(
        ui.painter(),
        donut_center,
        40.0,
        10.0,
        &[(frac, SYSTEM_BLUE), (swap_frac * 0.1, SYSTEM_ORANGE)],
        &pct_str,
        theme,
    );

    let info_rect = egui::Rect::from_min_max(
        egui::pos2(dash.left() + 114.0, dash.top() + 14.0),
        egui::pos2(dash.right() - 2.0, dash.bottom() - 10.0),
    );
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(info_rect), |ui| {
        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
            ui.label(
                RichText::new(format!("{} total", format_bytes(snap.ram_total_bytes)))
                    .size(10.5)
                    .color(theme.text_muted),
            );
            ui.add_space(4.0);
            detail_row(ui, Some(SYSTEM_BLUE), "Used", &format_bytes(snap.ram_used_bytes), theme);
            detail_row(ui, Some(LIGHT_GRAY), "Free", &format_bytes(snap.ram_available_bytes), theme);
            detail_row(ui, Some(SYSTEM_ORANGE), "Swap", &format_bytes(snap.swap_used_bytes), theme);
        });
    });

    section_header(ui, "Memory history", theme);
    let (chart_rect, _) = ui.allocate_exact_size(
        Vec2::new(POPUP_WIDTH, POPUP_CHART_HEIGHT),
        egui::Sense::hover(),
    );
    draw_popup_line_chart(ui.painter(), chart_rect, &snap.ram_history, SYSTEM_BLUE, theme);

    section_header(ui, "Details", theme);
    let free_frac = (1.0 - frac).max(0.0);
    let pressure = if frac >= 0.85 {
        ("Critical", SYSTEM_RED)
    } else if frac >= 0.70 {
        ("Warning", SYSTEM_ORANGE)
    } else {
        ("Normal", SYSTEM_GREEN)
    };
    let (sbar, _) = ui.allocate_exact_size(Vec2::new(POPUP_WIDTH - 4.0, 10.0), egui::Sense::hover());
    draw_stacked_bar(
        ui.painter(),
        sbar,
        &[
            (frac, SYSTEM_BLUE),
            ((swap_frac * 0.15).min(free_frac), SYSTEM_ORANGE),
            (free_frac, LIGHT_GRAY),
        ],
        theme,
    );
    ui.add_space(4.0);
    detail_row(ui, Some(SYSTEM_BLUE), "In use", &format_bytes(snap.ram_used_bytes), theme);
    detail_row(ui, Some(LIGHT_GRAY), "Available", &format_bytes(snap.ram_available_bytes), theme);
    detail_row(
        ui,
        Some(SYSTEM_ORANGE),
        "Swap used / total",
        &format!("{} / {}", format_bytes(snap.swap_used_bytes), format_bytes(snap.swap_total_bytes)),
        theme,
    );
    detail_row(ui, Some(pressure.1), "Memory pressure", pressure.0, theme);

    render_processes(ui, &snap.top_ram_processes, true, theme);
}

fn render_disk_body(ui: &mut Ui, snap: &TelemetrySnapshot, theme: &Theme) {
    let frac = snap.disk_fraction();
    let pct_str = format!("{}%", (frac * 100.0).round() as u32);
    let free = snap.disk_capacity_total.saturating_sub(snap.disk_used_total);

    let (dash, _) = ui.allocate_exact_size(
        Vec2::new(POPUP_WIDTH, POPUP_DASHBOARD_HEIGHT - 8.0),
        egui::Sense::hover(),
    );
    let donut_center = egui::pos2(dash.left() + 56.0, dash.center().y);
    draw_donut_chart(
        ui.painter(),
        donut_center,
        40.0,
        10.0,
        &[(frac, SYSTEM_GREEN)],
        &pct_str,
        theme,
    );

    let info_rect = egui::Rect::from_min_max(
        egui::pos2(dash.left() + 114.0, dash.top() + 14.0),
        egui::pos2(dash.right() - 2.0, dash.bottom() - 10.0),
    );
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(info_rect), |ui| {
        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
            ui.label(
                RichText::new(format!("{} drives", snap.disks.len()))
                    .size(10.5)
                    .color(theme.text_muted),
            );
            ui.add_space(4.0);
            detail_row(ui, Some(SYSTEM_GREEN), "Used", &format_bytes(snap.disk_used_total), theme);
            detail_row(ui, Some(LIGHT_GRAY), "Free", &format_bytes(free), theme);
            detail_row(ui, Some(SYSTEM_BLUE), "Read", &format_speed(snap.disk_read_bps), theme);
        });
    });

    section_header(ui, "Activity", theme);
    let (chart_rect, _) = ui.allocate_exact_size(
        Vec2::new(POPUP_WIDTH, POPUP_CHART_HEIGHT),
        egui::Sense::hover(),
    );
    draw_mirrored_chart(
        ui.painter(),
        chart_rect,
        &snap.disk_write_history,
        SYSTEM_RED,
        &snap.disk_read_history,
        SYSTEM_BLUE,
        POPUP_HISTORY_CAP,
        theme,
    );
    detail_row(ui, Some(SYSTEM_RED), "Write speed", &format_speed(snap.disk_write_bps), theme);
    detail_row(ui, Some(SYSTEM_BLUE), "Read speed", &format_speed(snap.disk_read_bps), theme);

    section_header(ui, "Drives", theme);
    for d in &snap.disks {
        let df = if d.total_bytes > 0 {
            d.used_bytes as f32 / d.total_bytes as f32
        } else {
            0.0
        };
        detail_row(
            ui,
            Some(usage_color(df)),
            &format!("{} ({})", d.mount, d.name.chars().take(12).collect::<String>()),
            &format!("{} / {}", format_bytes(d.used_bytes), format_bytes(d.total_bytes)),
            theme,
        );
        let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(POPUP_WIDTH - 8.0, 5.0), egui::Sense::hover());
        ui.painter().rect_filled(bar_rect, 2.5, theme.track_bg);
        let fill_w = (bar_rect.width() * df.clamp(0.0, 1.0)).max(2.0);
        let fill = egui::Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height()));
        ui.painter().rect_filled(fill, 2.5, usage_color(df));
        ui.add_space(4.0);
    }
}

fn render_network_body(ui: &mut Ui, snap: &TelemetrySnapshot, theme: &Theme) {
    section_header(ui, "Bandwidth", theme);
    let (chart_rect, _) = ui.allocate_exact_size(Vec2::new(POPUP_WIDTH, 100.0), egui::Sense::hover());
    draw_mirrored_chart(
        ui.painter(),
        chart_rect,
        &snap.net_up_history,
        SYSTEM_RED,
        &snap.net_down_history,
        SYSTEM_BLUE,
        POPUP_HISTORY_CAP,
        theme,
    );

    section_header(ui, "Connectivity history", theme);
    let (grid_rect, _) = ui.allocate_exact_size(Vec2::new(POPUP_WIDTH, 24.0), egui::Sense::hover());
    draw_connectivity_grid(ui.painter(), grid_rect, &snap.net_connectivity_history, theme);
    let status_text = if snap.net_online {
        match snap.net_latency_ms {
            Some(ms) => format!("Online ({} ms)", ms),
            None => "Online".into(),
        }
    } else {
        "Offline".into()
    };
    detail_row(ui, Some(if snap.net_online { SYSTEM_GREEN } else { SYSTEM_RED }), "Status", &status_text, theme);

    section_header(ui, "Current speed", theme);
    detail_row(ui, Some(SYSTEM_RED), "Upload", &format_speed(snap.net_up_bps), theme);
    detail_row(ui, Some(SYSTEM_BLUE), "Download", &format_speed(snap.net_down_bps), theme);

    section_header(ui, "Session totals", theme);
    detail_row(ui, Some(SYSTEM_RED), "Uploaded", &format_bytes(snap.net_total_tx), theme);
    detail_row(ui, Some(SYSTEM_BLUE), "Downloaded", &format_bytes(snap.net_total_rx), theme);

    section_header(ui, "Interface", theme);
    let iface = if snap.net_interface.is_empty() {
        "Active adapter".to_string()
    } else {
        snap.net_interface.chars().take(24).collect()
    };
    detail_row(ui, None, "Adapter", &iface, theme);
    detail_row(ui, None, "Local IP", &snap.net_local_ip, theme);
    detail_row(ui, None, "Host", &snap.host_name, theme);
}

fn render_battery_body(ui: &mut Ui, snap: &TelemetrySnapshot, theme: &Theme) {
    let (dash, _) = ui.allocate_exact_size(Vec2::new(POPUP_WIDTH, 88.0), egui::Sense::hover());
    let bat_rect = egui::Rect::from_center_size(
        egui::pos2(dash.left() + 68.0, dash.center().y),
        Vec2::new(108.0, 44.0),
    );
    draw_battery_graphic(ui.painter(), bat_rect, snap.battery_percent, snap.battery_charging, theme);

    let state = if snap.battery_charging {
        "Charging"
    } else if snap.battery_ac_online {
        "On AC Power"
    } else {
        "On Battery"
    };
    let info_rect = egui::Rect::from_min_max(
        egui::pos2(dash.left() + 136.0, dash.top() + 20.0),
        egui::pos2(dash.right() - 4.0, dash.bottom() - 16.0),
    );
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(info_rect), |ui| {
        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
            ui.label(
                RichText::new(format!("{}%", snap.battery_percent))
                    .size(20.0)
                    .color(theme.text_primary),
            );
            ui.label(RichText::new(state).size(11.0).color(theme.text_secondary));
        });
    });

    section_header(ui, "Level history", theme);
    let (chart_rect, _) = ui.allocate_exact_size(
        Vec2::new(POPUP_WIDTH, POPUP_CHART_HEIGHT),
        egui::Sense::hover(),
    );
    draw_popup_line_chart(ui.painter(), chart_rect, &snap.battery_history, SYSTEM_GREEN, theme);

    section_header(ui, "Details", theme);
    detail_row(ui, Some(SYSTEM_GREEN), "Source", if snap.battery_ac_online { "AC Power" } else { "Battery" }, theme);
    detail_row(ui, None, "Status", state, theme);
    let rem_str = match snap.battery_remaining_secs {
        Some(secs) => {
            let h = secs / 3600;
            let m = (secs % 3600) / 60;
            if h > 0 { format!("{}h {}m", h, m) } else { format!("{}m", m) }
        }
        None => if snap.battery_ac_online { "On AC".into() } else { "Calculating...".into() },
    };
    detail_row(ui, None, "Time remaining", &rem_str, theme);
}

fn is_leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if is_leap_year(y) { 29 } else { 28 },
        _ => 30,
    }
}

fn month_name(m: u32) -> &'static str {
    match m {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

// Sakamoto's algorithm -> 0 = Sunday .. 6 = Saturday
fn first_weekday_of_month(y: i32, m: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let yy = if m < 3 { y - 1 } else { y };
    let w = (yy + yy / 4 - yy / 100 + yy / 400 + T[(m - 1) as usize] + 1) % 7;
    w as u32
}

fn render_clock_body(ui: &mut Ui, snap: &TelemetrySnapshot, theme: &Theme) {
    let loc = snap.local_time;
    let utc = snap.utc_time;

    ui.add_space(4.0);
    ui.label(
        RichText::new(format!("{} {}", month_name(loc.month), loc.year))
            .size(15.0)
            .color(theme.text_primary),
    );
    ui.add_space(6.0);

    // Calendar grid matching exelban/stats Clock popup
    let (grid_rect, _) = ui.allocate_exact_size(Vec2::new(POPUP_WIDTH, 168.0), egui::Sense::hover());
    let col_w = grid_rect.width() / 7.0;
    let row_h = 24.0;
    for (i, d) in ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].iter().enumerate() {
        let cx = grid_rect.left() + col_w * (i as f32 + 0.5);
        ui.painter().text(
            egui::pos2(cx, grid_rect.top() + 10.0),
            egui::Align2::CENTER_CENTER,
            *d,
            egui::FontId::proportional(9.5),
            theme.text_muted,
        );
    }

    let first_wd = first_weekday_of_month(loc.year, loc.month);
    let dim = days_in_month(loc.year, loc.month);
    for day in 1..=dim {
        let idx = first_wd + day - 1;
        let col = idx % 7;
        let row = idx / 7;
        let cx = grid_rect.left() + col_w * (col as f32 + 0.5);
        let cy = grid_rect.top() + 34.0 + row as f32 * row_h;
        let is_today = day == loc.day;
        if is_today {
            ui.painter().circle_filled(egui::pos2(cx, cy), 10.5, SYSTEM_RED);
        }
        ui.painter().text(
            egui::pos2(cx, cy),
            egui::Align2::CENTER_CENTER,
            format!("{}", day),
            egui::FontId::monospace(10.5),
            if is_today { Color32::WHITE } else { theme.text_primary },
        );
    }

    section_header(ui, "Clocks", theme);
    detail_row(
        ui,
        Some(SYSTEM_RED),
        "Local time",
        &format!("{:02}:{:02}:{:02}", loc.hour, loc.minute, loc.second),
        theme,
    );
    detail_row(
        ui,
        Some(SYSTEM_BLUE),
        "UTC",
        &format!("{:02}:{:02}:{:02}", utc.hour, utc.minute, utc.second),
        theme,
    );
    detail_row(
        ui,
        None,
        "Date",
        &format!("{:04}-{:02}-{:02}", loc.year, loc.month, loc.day),
        theme,
    );
}
