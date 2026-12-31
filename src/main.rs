#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod constants;
mod popups;
mod telemetry;
mod widgets;

use std::time::Duration;

use eframe::egui;
use egui::{Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, ViewportBuilder, ViewportClass, ViewportId};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use config::AppConfig;
use constants::*;
use telemetry::TelemetryReader;
use widgets::{
    draw_battery_widget, draw_clock_widget, draw_icon_close, draw_icon_sliders, draw_mini_widget,
    draw_sparkline, draw_speed_widget,
};

struct WinStatsApp {
    reader: TelemetryReader,
    config: AppConfig,
    open_popup: Option<ModuleId>,
    popup_pinned: bool,
    bar_pos: Option<Pos2>,
    last_bar_width: f32,
    show_settings: bool,
    bar_visible: bool,
    _tray: Option<TrayIcon>,
    tray_toggle_id: Option<tray_icon::menu::MenuId>,
    tray_quit_id: Option<tray_icon::menu::MenuId>,
}

fn build_tray_icon() -> Option<(TrayIcon, tray_icon::menu::MenuId, tray_icon::menu::MenuId)> {
    // 16x16 crisp bar-chart icon matching Stats palette (dark badge + blue/green/orange bars)
    let w = 16usize;
    let h = 16usize;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let in_box = x >= 1 && x <= 14 && y >= 1 && y <= 14;
            if in_box {
                rgba[i] = 28;
                rgba[i + 1] = 30;
                rgba[i + 2] = 36;
                rgba[i + 3] = 255;
            }
            // Three mini bars: blue, orange, green
            if (x == 3 || x == 4) && y >= 7 && y <= 12 {
                rgba[i] = 10; rgba[i + 1] = 132; rgba[i + 2] = 255; rgba[i + 3] = 255;
            } else if (x == 7 || x == 8) && y >= 4 && y <= 12 {
                rgba[i] = 255; rgba[i + 1] = 159; rgba[i + 2] = 10; rgba[i + 3] = 255;
            } else if (x == 11 || x == 12) && y >= 6 && y <= 12 {
                rgba[i] = 48; rgba[i + 1] = 209; rgba[i + 2] = 88; rgba[i + 3] = 255;
            }
        }
    }
    let icon = Icon::from_rgba(rgba, w as u32, h as u32).ok()?;
    let menu = Menu::new();
    let toggle_item = MenuItem::new("Show / Hide Bar", true, None);
    let quit_item = MenuItem::new("Quit WinStats", true, None);
    let toggle_id = toggle_item.id().clone();
    let quit_id = quit_item.id().clone();
    let _ = menu.append(&toggle_item);
    let _ = menu.append(&quit_item);
    let tray = TrayIconBuilder::new()
        .with_tooltip("WinStats")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .build()
        .ok()?;
    Some((tray, toggle_id, quit_id))
}

impl WinStatsApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let config = AppConfig::load();
        let reader = TelemetryReader::start(config.refresh_ms);
        let bar_pos = config.bar_x.zip(config.bar_y).map(|(x, y)| Pos2::new(x, y));
        let (tray, tray_toggle_id, tray_quit_id) = match build_tray_icon() {
            Some((t, tid, qid)) => (Some(t), Some(tid), Some(qid)),
            None => (None, None, None),
        };
        Self {
            reader,
            config,
            open_popup: None,
            popup_pinned: false,
            bar_pos,
            last_bar_width: 0.0,
            show_settings: false,
            bar_visible: true,
            _tray: tray,
            tray_toggle_id,
            tray_quit_id,
        }
    }

    fn enabled_modules(&self, has_battery: bool) -> Vec<ModuleId> {
        let mut list = Vec::new();
        if self.config.show_cpu {
            list.push(ModuleId::Cpu);
        }
        if self.config.show_gpu {
            list.push(ModuleId::Gpu);
        }
        if self.config.show_ram {
            list.push(ModuleId::Ram);
        }
        if self.config.show_disk {
            list.push(ModuleId::Disk);
        }
        if self.config.show_network {
            list.push(ModuleId::Network);
        }
        if self.config.show_battery && has_battery {
            list.push(ModuleId::Battery);
        }
        if self.config.show_clock {
            list.push(ModuleId::Clock);
        }
        list
    }

    fn bar_width(&self, has_battery: bool) -> f32 {
        let mut w = BAR_PAD_X * 2.0 + 18.0 + 22.0 + 20.0;
        for m in self.enabled_modules(has_battery) {
            w += match m {
                ModuleId::Cpu | ModuleId::Ram => WIDGET_MINI_WIDTH + WIDGET_CHART_WIDTH + 4.0,
                ModuleId::Gpu | ModuleId::Disk => WIDGET_MINI_WIDTH,
                ModuleId::Network => WIDGET_SPEED_WIDTH,
                ModuleId::Battery => WIDGET_BATTERY_WIDTH,
                ModuleId::Clock => WIDGET_CLOCK_WIDTH,
            } + BAR_SPACING;
        }
        w.max(140.0)
    }

    fn popup_height(module: ModuleId) -> f32 {
        match module {
            ModuleId::Cpu => 800.0,
            ModuleId::Gpu => 380.0,
            ModuleId::Ram => 665.0,
            ModuleId::Disk => 440.0,
            ModuleId::Network => 560.0,
            ModuleId::Battery => 355.0,
            ModuleId::Clock => 375.0,
        }
    }

    fn toggle_module_popup(&mut self, module: ModuleId) {
        self.show_settings = false;
        if self.open_popup == Some(module) {
            self.open_popup = None;
            self.popup_pinned = false;
        } else {
            self.open_popup = Some(module);
        }
    }

    fn popup_origin(&self, popup_h: f32) -> [f32; 2] {
        let Some(pos) = self.bar_pos else {
            return [24.0, 62.0];
        };
        let x = pos.x.max(8.0);
        let y = if pos.y > popup_h + 24.0 {
            pos.y - popup_h - 6.0
        } else {
            pos.y + BAR_HEIGHT + 6.0
        };
        [x, y]
    }
}

impl eframe::App for WinStatsApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let t = Theme::from_light_mode(self.config.light_mode);
        [
            t.bg_bar.r() as f32 / 255.0,
            t.bg_bar.g() as f32 / 255.0,
            t.bg_bar.b() as f32 / 255.0,
            1.0,
        ]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(self.config.refresh_ms.clamp(250, 1000)));

        // Handle system tray menu & left-click events
        if let Ok(event) = MenuEvent::receiver().try_recv() {
            if Some(&event.id) == self.tray_toggle_id.as_ref() {
                self.bar_visible = !self.bar_visible;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(self.bar_visible));
                if !self.bar_visible {
                    self.open_popup = None;
                    self.show_settings = false;
                }
            } else if Some(&event.id) == self.tray_quit_id.as_ref() {
                if let Some(pos) = self.bar_pos {
                    self.config.bar_x = Some(pos.x);
                    self.config.bar_y = Some(pos.y);
                }
                self.config.save();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }
        if let Ok(TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }) = TrayIconEvent::receiver().try_recv()
        {
            self.bar_visible = !self.bar_visible;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(self.bar_visible));
            if !self.bar_visible {
                self.open_popup = None;
                self.show_settings = false;
            }
        }

        let theme = Theme::from_light_mode(self.config.light_mode);
        let snap = self.reader.snapshot();
        let target_w = self.bar_width(snap.battery_present);
        if (target_w - self.last_bar_width).abs() > 0.5 {
            self.last_bar_width = target_w;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(target_w, BAR_HEIGHT)));
        }

        if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
            self.bar_pos = Some(outer.min);
        }

        let mut visuals = if self.config.light_mode {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        visuals.panel_fill = theme.bg_bar;
        visuals.window_fill = theme.bg_popup;
        ctx.set_visuals(visuals);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme.bg_bar))
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();
                ui.painter().rect_filled(full_rect, 0.0, theme.bg_bar);
                ui.painter().rect_stroke(
                    full_rect,
                    0.0,
                    Stroke::new(1.0_f32, theme.border),
                    StrokeKind::Inside,
                );

                let mut x = full_rect.left() + BAR_PAD_X;
                let center_y = full_rect.center().y;

                // Drag handle
                let drag_rect = Rect::from_center_size(Pos2::new(x + 6.0, center_y), Vec2::new(12.0, BAR_HEIGHT - 6.0));
                let drag_resp = ui.interact(drag_rect, ui.id().with("bar_drag"), Sense::drag());
                if drag_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if drag_resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::Grab);
                }
                for row in [-5.0, 0.0, 5.0] {
                    for col in [-2.0, 2.0] {
                        ui.painter().circle_filled(
                            Pos2::new(drag_rect.center().x + col, center_y + row),
                            1.15,
                            theme.text_muted,
                        );
                    }
                }
                x += 18.0;

                for m in self.enabled_modules(snap.battery_present) {
                    let is_active = self.open_popup == Some(m) && !self.show_settings;
                    match m {
                        ModuleId::Cpu => {
                            let w = WIDGET_MINI_WIDTH + WIDGET_CHART_WIDTH + 4.0;
                            let rect = Rect::from_center_size(Pos2::new(x + w / 2.0, center_y), Vec2::new(w, WIDGET_HEIGHT));
                            let resp = ui.interact(rect, ui.id().with("w_cpu"), Sense::click());
                            let mini = Rect::from_min_size(rect.min, Vec2::new(WIDGET_MINI_WIDTH, WIDGET_HEIGHT));
                            let chart = Rect::from_min_size(Pos2::new(rect.left() + WIDGET_MINI_WIDTH + 2.0, rect.top() + 3.0), Vec2::new(WIDGET_CHART_WIDTH, WIDGET_HEIGHT - 6.0));
                            let color = usage_color(snap.cpu_total);
                            draw_mini_widget(ui.painter(), mini, "CPU", snap.cpu_total, color, is_active, resp.hovered(), &theme);
                            draw_sparkline(ui.painter(), chart, &snap.cpu_history, WIDGET_HISTORY_CAP, color, Some(1.0), &theme);
                            if resp.clicked() { self.toggle_module_popup(ModuleId::Cpu); }
                            x += w + BAR_SPACING;
                        }
                        ModuleId::Gpu => {
                            let w = WIDGET_MINI_WIDTH;
                            let rect = Rect::from_center_size(Pos2::new(x + w / 2.0, center_y), Vec2::new(w, WIDGET_HEIGHT));
                            let resp = ui.interact(rect, ui.id().with("w_gpu"), Sense::click());
                            let color = if snap.gpu_usage >= 0.60 { usage_color(snap.gpu_usage) } else { SYSTEM_TEAL };
                            draw_mini_widget(ui.painter(), rect, "GPU", snap.gpu_usage, color, is_active, resp.hovered(), &theme);
                            if resp.clicked() { self.toggle_module_popup(ModuleId::Gpu); }
                            x += w + BAR_SPACING;
                        }
                        ModuleId::Ram => {
                            let w = WIDGET_MINI_WIDTH + WIDGET_CHART_WIDTH + 4.0;
                            let rect = Rect::from_center_size(Pos2::new(x + w / 2.0, center_y), Vec2::new(w, WIDGET_HEIGHT));
                            let resp = ui.interact(rect, ui.id().with("w_ram"), Sense::click());
                            let frac = snap.ram_fraction();
                            let mini = Rect::from_min_size(rect.min, Vec2::new(WIDGET_MINI_WIDTH, WIDGET_HEIGHT));
                            let chart = Rect::from_min_size(Pos2::new(rect.left() + WIDGET_MINI_WIDTH + 2.0, rect.top() + 3.0), Vec2::new(WIDGET_CHART_WIDTH, WIDGET_HEIGHT - 6.0));
                            let color = usage_color(frac);
                            draw_mini_widget(ui.painter(), mini, "RAM", frac, color, is_active, resp.hovered(), &theme);
                            draw_sparkline(ui.painter(), chart, &snap.ram_history, WIDGET_HISTORY_CAP, color, Some(1.0), &theme);
                            if resp.clicked() { self.toggle_module_popup(ModuleId::Ram); }
                            x += w + BAR_SPACING;
                        }
                        ModuleId::Disk => {
                            let w = WIDGET_MINI_WIDTH;
                            let rect = Rect::from_center_size(Pos2::new(x + w / 2.0, center_y), Vec2::new(w, WIDGET_HEIGHT));
                            let resp = ui.interact(rect, ui.id().with("w_disk"), Sense::click());
                            draw_mini_widget(ui.painter(), rect, "DSK", snap.disk_fraction(), SYSTEM_GREEN, is_active, resp.hovered(), &theme);
                            if resp.clicked() { self.toggle_module_popup(ModuleId::Disk); }
                            x += w + BAR_SPACING;
                        }
                        ModuleId::Network => {
                            let w = WIDGET_SPEED_WIDTH;
                            let rect = Rect::from_center_size(Pos2::new(x + w / 2.0, center_y), Vec2::new(w, WIDGET_HEIGHT));
                            let resp = ui.interact(rect, ui.id().with("w_net"), Sense::click());
                            draw_speed_widget(ui.painter(), rect, snap.net_up_bps, snap.net_down_bps, is_active, resp.hovered(), &theme);
                            if resp.clicked() { self.toggle_module_popup(ModuleId::Network); }
                            x += w + BAR_SPACING;
                        }
                        ModuleId::Battery => {
                            let w = WIDGET_BATTERY_WIDTH;
                            let rect = Rect::from_center_size(Pos2::new(x + w / 2.0, center_y), Vec2::new(w, WIDGET_HEIGHT));
                            let resp = ui.interact(rect, ui.id().with("w_bat"), Sense::click());
                            draw_battery_widget(ui.painter(), rect, snap.battery_percent, snap.battery_charging, is_active, resp.hovered(), &theme);
                            if resp.clicked() { self.toggle_module_popup(ModuleId::Battery); }
                            x += w + BAR_SPACING;
                        }
                        ModuleId::Clock => {
                            let w = WIDGET_CLOCK_WIDTH;
                            let rect = Rect::from_center_size(Pos2::new(x + w / 2.0, center_y), Vec2::new(w, WIDGET_HEIGHT));
                            let resp = ui.interact(rect, ui.id().with("w_clk"), Sense::click());
                            let lt = snap.local_time;
                            let t_str = format!("{:02}:{:02}:{:02}", lt.hour, lt.minute, lt.second);
                            let d_str = format!("{:02}/{:02}/{}", lt.month, lt.day, lt.year);
                            draw_clock_widget(ui.painter(), rect, &t_str, &d_str, is_active, resp.hovered(), &theme);
                            if resp.clicked() { self.toggle_module_popup(ModuleId::Clock); }
                            x += w + BAR_SPACING;
                        }
                    }
                }

                // Settings button
                let gear_rect = Rect::from_center_size(Pos2::new(x + 9.0, center_y), Vec2::splat(20.0));
                let gear_resp = ui.interact(gear_rect, ui.id().with("gear"), Sense::click());
                if gear_resp.hovered() || self.show_settings {
                    ui.painter().rect_filled(gear_rect, 4.0, theme.bg_hover);
                }
                draw_icon_sliders(
                    ui.painter(),
                    gear_rect.center(),
                    if self.show_settings { SYSTEM_BLUE } else { theme.text_secondary },
                );
                if gear_resp.on_hover_text("Settings").clicked() {
                    self.show_settings = !self.show_settings;
                    if self.show_settings { self.open_popup = None; }
                }
                x += 22.0;

                // Close button
                let close_rect = Rect::from_center_size(Pos2::new(x + 9.0, center_y), Vec2::splat(18.0));
                let close_resp = ui.interact(close_rect, ui.id().with("quit"), Sense::click());
                if close_resp.hovered() {
                    ui.painter().rect_filled(close_rect, 4.0, SYSTEM_RED);
                }
                draw_icon_close(
                    ui.painter(),
                    close_rect.center(),
                    if close_resp.hovered() { egui::Color32::WHITE } else { theme.text_muted },
                );
                if close_resp.on_hover_text("Quit WinStats").clicked() {
                    if let Some(pos) = self.bar_pos {
                        self.config.bar_x = Some(pos.x);
                        self.config.bar_y = Some(pos.y);
                    }
                    self.config.save();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

        // Settings popup
        if self.show_settings {
            let popup_pos = self.popup_origin(290.0);
            let builder = ViewportBuilder::default()
                .with_title("WinStats Settings")
                .with_inner_size([POPUP_TOTAL_WIDTH, 290.0])
                .with_position(popup_pos)
                .with_decorations(false)
                .with_always_on_top()
                .with_resizable(false)
                .with_transparent(false)
                .with_taskbar(false);

            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("winstats_settings"),
                builder,
                |ctx, class| {
                    if class == ViewportClass::Embedded { return; }
                    let mut close_clicked = false;
                    egui::CentralPanel::default()
                        .frame(
                            egui::Frame::NONE
                                .fill(theme.bg_popup)
                                .stroke(Stroke::new(1.0_f32, theme.border))
                                .inner_margin(egui::Margin::same(12)),
                        )
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("Settings").size(14.0).color(theme.text_primary));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let (cr, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                    if resp.hovered() { ui.painter().rect_filled(cr, 4.0, theme.bg_hover); }
                                    draw_icon_close(ui.painter(), cr.center(), theme.text_secondary);
                                    if resp.clicked() { close_clicked = true; }
                                });
                            });
                            ui.separator();
                            let mut changed = false;
                            changed |= ui.checkbox(&mut self.config.show_cpu, "CPU module").changed();
                            changed |= ui.checkbox(&mut self.config.show_gpu, "GPU module").changed();
                            changed |= ui.checkbox(&mut self.config.show_ram, "RAM module").changed();
                            changed |= ui.checkbox(&mut self.config.show_disk, "Disk module").changed();
                            changed |= ui.checkbox(&mut self.config.show_network, "Network module").changed();
                            changed |= ui.checkbox(&mut self.config.show_battery, "Battery module").changed();
                            changed |= ui.checkbox(&mut self.config.show_clock, "Clock / Calendar module").changed();
                            ui.add_space(4.0);
                            changed |= ui.checkbox(&mut self.config.light_mode, "Light mode").changed();
                            ui.add_space(6.0);
                            let mut refresh = self.config.refresh_ms as f32 / 1000.0;
                            if ui.add(egui::Slider::new(&mut refresh, 0.25..=3.0).text("Refresh (s)")).changed() {
                                self.config.refresh_ms = (refresh * 1000.0).round() as u64;
                                self.reader.set_refresh_ms(self.config.refresh_ms);
                                changed = true;
                            }
                            if changed { self.config.save(); }
                        });
                    if close_clicked || ctx.input(|i| i.viewport().close_requested()) {
                        self.show_settings = false;
                    }
                },
            );
        }

        // Active module popup
        if let Some(module) = self.open_popup {
            let h = Self::popup_height(module);
            let popup_pos = self.popup_origin(h);
            let builder = ViewportBuilder::default()
                .with_title(format!("WinStats - {}", module.title()))
                .with_inner_size([POPUP_TOTAL_WIDTH, h])
                .with_position(popup_pos)
                .with_decorations(false)
                .with_always_on_top()
                .with_resizable(false)
                .with_transparent(false)
                .with_taskbar(false);

            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("winstats_popup"),
                builder,
                |ctx, class| {
                    if class == ViewportClass::Embedded { return; }
                    let mut action = popups::PopupAction::default();
                    egui::CentralPanel::default()
                        .frame(
                            egui::Frame::NONE
                                .fill(theme.bg_popup)
                                .stroke(Stroke::new(1.0_f32, theme.border)),
                        )
                        .show(ctx, |ui| {
                            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                                action = popups::render_popup(ui, module, &snap, self.popup_pinned, &theme);
                            });
                        });
                    if action.toggle_pin { self.popup_pinned = !self.popup_pinned; }
                    if action.close || ctx.input(|i| i.viewport().close_requested()) {
                        self.open_popup = None;
                        self.popup_pinned = false;
                    }
                },
            );
        }
    }
}

fn main() -> eframe::Result<()> {
    let config = AppConfig::load();
    let initial_pos = config.bar_x.zip(config.bar_y).unwrap_or((24.0, 24.0));

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("WinStats")
            .with_inner_size([520.0, BAR_HEIGHT])
            .with_position(initial_pos)
            .with_decorations(false)
            .with_always_on_top()
            .with_resizable(false)
            .with_transparent(false)
            .with_taskbar(false),
        ..Default::default()
    };

    eframe::run_native(
        "WinStats",
        options,
        Box::new(|cc| Ok(Box::new(WinStatsApp::new(cc)))),
    )
}
