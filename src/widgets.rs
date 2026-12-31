use std::collections::VecDeque;
use std::f32::consts::TAU;

use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

use crate::constants::*;

/// Draw a compact Stats-style `Mini` widget (label on top, % value below).
pub fn draw_mini_widget(
    painter: &Painter,
    rect: Rect,
    label: &str,
    value_frac: f32,
    color: Color32,
    active: bool,
    hovered: bool,
    theme: &Theme,
) {
    if active || hovered {
        let bg = if active { theme.bg_hover } else { theme.bg_surface };
        painter.rect_filled(rect, 5.0, bg);
    }
    if active {
        painter.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, theme.border), StrokeKind::Inside);
    }

    painter.text(
        Pos2::new(rect.center().x, rect.top() + 6.5),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(8.5),
        theme.text_secondary,
    );

    let pct = (value_frac.clamp(0.0, 1.0) * 100.0).round() as u32;
    painter.text(
        Pos2::new(rect.center().x, rect.bottom() - 8.5),
        Align2::CENTER_CENTER,
        format!("{}%", pct),
        FontId::monospace(11.0),
        color,
    );
}

/// Draw a mini sparkline chart inside a clean Stats-style box.
pub fn draw_sparkline(
    painter: &Painter,
    rect: Rect,
    history: &VecDeque<f32>,
    count: usize,
    color: Color32,
    max_override: Option<f32>,
    theme: &Theme,
) {
    painter.rect_filled(rect, 3.0, theme.chart_bg);
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, theme.border), StrokeKind::Inside);

    let n = count.min(history.len()).max(2);
    let start = history.len().saturating_sub(n);
    let max_val = max_override.unwrap_or_else(|| {
        let m = history.iter().skip(start).copied().fold(0.0f32, f32::max);
        if m <= 0.001 { 1.0 } else { m }
    });

    let inner = rect.shrink2(Vec2::new(1.5, 2.0));
    let step_x = inner.width() / (n - 1) as f32;
    let mut points = Vec::with_capacity(n);
    for (i, val) in history.iter().skip(start).enumerate() {
        let frac = (*val / max_val).clamp(0.0, 1.0);
        points.push(Pos2::new(inner.left() + i as f32 * step_x, inner.bottom() - frac * inner.height()));
    }

    let top_fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 80);
    let bot_fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 14);
    let mut mesh = Mesh::default();
    for p in &points {
        mesh.colored_vertex(*p, top_fill);
        mesh.colored_vertex(Pos2::new(p.x, inner.bottom()), bot_fill);
    }
    for i in 0..(points.len().saturating_sub(1)) {
        let a = (i * 2) as u32;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 2, a + 1, a + 3);
    }
    painter.add(mesh);
    painter.add(Shape::line(points, Stroke::new(1.25_f32, color)));
}

/// Draw a full popup single-series `LineChartView` matching Stats' flat, frameless style.
pub fn draw_popup_line_chart(
    painter: &Painter,
    rect: Rect,
    history: &VecDeque<f32>,
    color: Color32,
    theme: &Theme,
) {
    painter.rect_filled(rect, 4.0, theme.chart_bg);

    for frac in [0.33_f32, 0.66_f32] {
        let y = rect.bottom() - frac * rect.height();
        painter.line_segment(
            [Pos2::new(rect.left() + 2.0, y), Pos2::new(rect.right() - 2.0, y)],
            Stroke::new(1.0_f32, theme.chart_grid),
        );
    }

    let n = history.len().max(2);
    let inner = rect.shrink2(Vec2::new(1.0, 4.0));
    let step_x = inner.width() / (n - 1) as f32;
    let mut points = Vec::with_capacity(n);
    for (i, val) in history.iter().enumerate() {
        let frac = val.clamp(0.0, 1.0);
        points.push(Pos2::new(inner.left() + i as f32 * step_x, inner.bottom() - frac * inner.height()));
    }

    let top_fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 85);
    let bot_fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 10);
    let mut mesh = Mesh::default();
    for p in &points {
        mesh.colored_vertex(*p, top_fill);
        mesh.colored_vertex(Pos2::new(p.x, inner.bottom()), bot_fill);
    }
    for i in 0..(points.len().saturating_sub(1)) {
        let a = (i * 2) as u32;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 2, a + 1, a + 3);
    }
    painter.add(mesh);
    painter.add(Shape::line(points, Stroke::new(1.5_f32, color)));
}

/// Draw a donut `PieChartView` matching exelban/stats (`lineWidth: 10`, center value).
pub fn draw_donut_chart(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    thickness: f32,
    segments: &[(f32, Color32)],
    center_label: &str,
    theme: &Theme,
) {
    let seg_count = 64;
    let bg_stroke = Stroke::new(thickness, theme.track_bg);
    let mut bg_pts = Vec::with_capacity(seg_count + 1);
    for i in 0..=seg_count {
        let a = (i as f32 / seg_count as f32) * TAU - std::f32::consts::FRAC_PI_2;
        bg_pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    painter.add(Shape::line(bg_pts, bg_stroke));

    let mut angle = -std::f32::consts::FRAC_PI_2;
    for (frac, color) in segments {
        let f = frac.clamp(0.0, 1.0);
        if f <= 0.002 {
            continue;
        }
        let sweep = f * TAU;
        let steps = ((f * seg_count as f32).ceil() as usize).max(2);
        let mut pts = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let a = angle + (i as f32 / steps as f32) * sweep;
            pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
        }
        painter.add(Shape::line(pts, Stroke::new(thickness, *color)));
        angle += sweep;
    }

    painter.text(
        center,
        Align2::CENTER_CENTER,
        center_label,
        FontId::monospace(15.5),
        theme.text_primary,
    );
}

/// Draw compact Speed widget with painted red/blue vector arrows.
pub fn draw_speed_widget(
    painter: &Painter,
    rect: Rect,
    up_bps: f64,
    down_bps: f64,
    active: bool,
    hovered: bool,
    theme: &Theme,
) {
    if active || hovered {
        let bg = if active { theme.bg_hover } else { theme.bg_surface };
        painter.rect_filled(rect, 5.0, bg);
    }
    if active {
        painter.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, theme.border), StrokeKind::Inside);
    }

    let up_c = Pos2::new(rect.left() + 9.0, rect.top() + 7.5);
    painter.add(Shape::convex_polygon(
        vec![
            Pos2::new(up_c.x, up_c.y - 3.2),
            Pos2::new(up_c.x - 3.0, up_c.y + 2.4),
            Pos2::new(up_c.x + 3.0, up_c.y + 2.4),
        ],
        SYSTEM_RED,
        Stroke::NONE,
    ));
    painter.text(
        Pos2::new(rect.right() - 5.0, rect.top() + 7.5),
        Align2::RIGHT_CENTER,
        format_compact_speed(up_bps),
        FontId::monospace(9.5),
        theme.text_primary,
    );

    let dn_c = Pos2::new(rect.left() + 9.0, rect.bottom() - 7.5);
    painter.add(Shape::convex_polygon(
        vec![
            Pos2::new(dn_c.x, dn_c.y + 3.2),
            Pos2::new(dn_c.x - 3.0, dn_c.y - 2.4),
            Pos2::new(dn_c.x + 3.0, dn_c.y - 2.4),
        ],
        SYSTEM_BLUE,
        Stroke::NONE,
    ));
    painter.text(
        Pos2::new(rect.right() - 5.0, rect.bottom() - 7.5),
        Align2::RIGHT_CENTER,
        format_compact_speed(down_bps),
        FontId::monospace(9.5),
        theme.text_primary,
    );
}

fn format_compact_speed(bps: f64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    if bps >= GB {
        format!("{:.1}G", bps / GB)
    } else if bps >= MB {
        format!("{:.1}M", bps / MB)
    } else if bps >= KB {
        format!("{:.0}K", bps / KB)
    } else {
        format!("{:.0}B", bps)
    }
}

/// Draw per-core vertical bar chart matching exelban/stats `ColumnChartView`.
pub fn draw_cores_bar_chart(painter: &Painter, rect: Rect, cores: &[f32], theme: &Theme) {
    painter.rect_filled(rect, 4.0, theme.chart_bg);
    if cores.is_empty() {
        return;
    }
    let inner = rect.shrink2(Vec2::new(5.0, 5.0));
    let gap = 4.0;
    let total_gap = gap * (cores.len().saturating_sub(1)) as f32;
    let bar_w = ((inner.width() - total_gap) / cores.len() as f32).max(2.0);
    for (i, load) in cores.iter().enumerate() {
        let f = load.clamp(0.04, 1.0);
        let x = inner.left() + i as f32 * (bar_w + gap);
        let track = Rect::from_min_max(Pos2::new(x, inner.top()), Pos2::new(x + bar_w, inner.bottom()));
        painter.rect_filled(track, 2.0, theme.track_bg);
        let h = f * inner.height();
        let bar = Rect::from_min_max(Pos2::new(x, inner.bottom() - h), Pos2::new(x + bar_w, inner.bottom()));
        painter.rect_filled(bar, 2.0, usage_color(*load));
    }
}

/// Mirrored dual-series chart matching exelban/stats Disk/Network popups.
pub fn draw_mirrored_chart(
    painter: &Painter,
    rect: Rect,
    series_up: &VecDeque<f32>,
    color_up: Color32,
    series_down: &VecDeque<f32>,
    color_down: Color32,
    count: usize,
    theme: &Theme,
) {
    painter.rect_filled(rect, 4.0, theme.chart_bg);
    let mid_y = rect.center().y;
    let half_h = (rect.height() * 0.5 - 4.0).max(4.0);

    painter.line_segment(
        [Pos2::new(rect.left() + 2.0, mid_y), Pos2::new(rect.right() - 2.0, mid_y)],
        Stroke::new(1.0_f32, theme.border),
    );

    let n = count.min(series_up.len()).min(series_down.len()).max(2);
    let start_u = series_up.len().saturating_sub(n);
    let start_d = series_down.len().saturating_sub(n);
    let max_u = series_up.iter().skip(start_u).copied().fold(0.0f32, f32::max);
    let max_d = series_down.iter().skip(start_d).copied().fold(0.0f32, f32::max);
    let max_val = max_u.max(max_d).max(1024.0);

    let inner_left = rect.left() + 2.0;
    let inner_w = (rect.width() - 4.0).max(1.0);
    let step_x = inner_w / (n - 1) as f32;

    let mut up_pts = Vec::with_capacity(n);
    for (i, val) in series_up.iter().skip(start_u).enumerate() {
        let f = (*val / max_val).clamp(0.0, 1.0);
        up_pts.push(Pos2::new(inner_left + i as f32 * step_x, mid_y - f * half_h));
    }
    let up_top = Color32::from_rgba_unmultiplied(color_up.r(), color_up.g(), color_up.b(), 120);
    let up_bot = Color32::from_rgba_unmultiplied(color_up.r(), color_up.g(), color_up.b(), 20);
    let mut up_mesh = Mesh::default();
    for p in &up_pts {
        up_mesh.colored_vertex(*p, up_top);
        up_mesh.colored_vertex(Pos2::new(p.x, mid_y), up_bot);
    }
    for i in 0..(up_pts.len().saturating_sub(1)) {
        let a = (i * 2) as u32;
        up_mesh.add_triangle(a, a + 1, a + 2);
        up_mesh.add_triangle(a + 2, a + 1, a + 3);
    }
    painter.add(up_mesh);
    painter.add(Shape::line(up_pts, Stroke::new(1.3_f32, color_up)));

    let mut dn_pts = Vec::with_capacity(n);
    for (i, val) in series_down.iter().skip(start_d).enumerate() {
        let f = (*val / max_val).clamp(0.0, 1.0);
        dn_pts.push(Pos2::new(inner_left + i as f32 * step_x, mid_y + f * half_h));
    }
    let dn_top = Color32::from_rgba_unmultiplied(color_down.r(), color_down.g(), color_down.b(), 20);
    let dn_bot = Color32::from_rgba_unmultiplied(color_down.r(), color_down.g(), color_down.b(), 120);
    let mut dn_mesh = Mesh::default();
    for p in &dn_pts {
        dn_mesh.colored_vertex(Pos2::new(p.x, mid_y), dn_top);
        dn_mesh.colored_vertex(*p, dn_bot);
    }
    for i in 0..(dn_pts.len().saturating_sub(1)) {
        let a = (i * 2) as u32;
        dn_mesh.add_triangle(a, a + 1, a + 2);
        dn_mesh.add_triangle(a + 2, a + 1, a + 3);
    }
    painter.add(dn_mesh);
    painter.add(Shape::line(dn_pts, Stroke::new(1.3_f32, color_down)));
}

/// Connectivity history squares matching exelban/stats Network popup.
pub fn draw_connectivity_grid(
    painter: &Painter,
    rect: Rect,
    history: &VecDeque<bool>,
    theme: &Theme,
) {
    let cols = 20usize;
    let rows = 2usize;
    let gap = 2.0_f32;
    let cell_w = ((rect.width() - gap * (cols - 1) as f32) / cols as f32).max(4.0);
    let cell_h = ((rect.height() - gap * (rows - 1) as f32) / rows as f32).max(4.0);

    let total = cols * rows;
    let pad = total.saturating_sub(history.len());
    for i in 0..total {
        let col = i % cols;
        let row = i / cols;
        let x = rect.left() + col as f32 * (cell_w + gap);
        let y = rect.top() + row as f32 * (cell_h + gap);
        let c = if i < pad {
            theme.track_bg
        } else {
            let ok = history.get(i - pad).copied().unwrap_or(false);
            if ok { SYSTEM_GREEN } else { SYSTEM_RED }
        };
        painter.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(cell_w, cell_h)), 1.5, c);
    }
}

/// Horizontal stacked bar matching exelban/stats RAM details breakdown.
pub fn draw_stacked_bar(painter: &Painter, rect: Rect, segments: &[(f32, Color32)], theme: &Theme) {
    painter.rect_filled(rect, 3.0, theme.track_bg);
    let mut x = rect.left();
    for (frac, color) in segments {
        let w = (rect.width() * frac.clamp(0.0, 1.0)).max(0.0);
        if w < 1.0 {
            continue;
        }
        let end = (x + w).min(rect.right());
        let seg = Rect::from_min_max(Pos2::new(x, rect.top()), Pos2::new(end, rect.bottom()));
        painter.rect_filled(seg, 0.0, *color);
        x = end;
    }
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, theme.border), StrokeKind::Inside);
}

/// Compact battery bar widget — red when <= 20% and not actively charging.
pub fn draw_battery_widget(
    painter: &Painter,
    rect: Rect,
    percent: u8,
    charging: bool,
    active: bool,
    hovered: bool,
    theme: &Theme,
) {
    if active || hovered {
        let bg = if active { theme.bg_hover } else { theme.bg_surface };
        painter.rect_filled(rect, 5.0, bg);
    }
    if active {
        painter.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, theme.border), StrokeKind::Inside);
    }

    let color = if charging {
        SYSTEM_GREEN
    } else if percent <= 20 {
        SYSTEM_RED
    } else if percent <= 40 {
        SYSTEM_ORANGE
    } else {
        SYSTEM_GREEN
    };

    painter.text(
        Pos2::new(rect.center().x, rect.top() + 6.5),
        Align2::CENTER_CENTER,
        if charging { "CHG" } else { "BAT" },
        FontId::proportional(8.5),
        theme.text_secondary,
    );
    painter.text(
        Pos2::new(rect.center().x, rect.bottom() - 8.5),
        Align2::CENTER_CENTER,
        format!("{}%", percent),
        FontId::monospace(11.0),
        color,
    );
}

/// Compact clock widget matching exelban/stats `Date.swift`.
pub fn draw_clock_widget(
    painter: &Painter,
    rect: Rect,
    time_text: &str,
    date_text: &str,
    active: bool,
    hovered: bool,
    theme: &Theme,
) {
    if active || hovered {
        let bg = if active { theme.bg_hover } else { theme.bg_surface };
        painter.rect_filled(rect, 5.0, bg);
    }
    if active {
        painter.rect_stroke(rect, 5.0, Stroke::new(1.0_f32, theme.border), StrokeKind::Inside);
    }
    painter.text(
        Pos2::new(rect.center().x, rect.top() + 7.5),
        Align2::CENTER_CENTER,
        time_text,
        FontId::monospace(10.5),
        theme.text_primary,
    );
    painter.text(
        Pos2::new(rect.center().x, rect.bottom() - 6.5),
        Align2::CENTER_CENTER,
        date_text,
        FontId::proportional(8.0),
        theme.text_secondary,
    );
}

/// Large battery graphic inside the Battery popup matching exelban/stats.
pub fn draw_battery_graphic(painter: &Painter, rect: Rect, percent: u8, charging: bool, theme: &Theme) {
    let body = Rect::from_min_max(rect.min, Pos2::new(rect.right() - 5.0, rect.bottom()));
    let nub = Rect::from_center_size(
        Pos2::new(rect.right() - 2.0, rect.center().y),
        Vec2::new(4.0, rect.height() * 0.42),
    );
    painter.rect_filled(body, 6.0, theme.chart_bg);
    painter.rect_stroke(body, 6.0, Stroke::new(1.5_f32, theme.text_secondary), StrokeKind::Inside);
    painter.rect_filled(nub, 2.0, theme.text_secondary);

    let fill_color = if charging {
        SYSTEM_GREEN
    } else if percent <= 20 {
        SYSTEM_RED
    } else if percent <= 40 {
        SYSTEM_ORANGE
    } else {
        SYSTEM_GREEN
    };
    let inner = body.shrink(3.5);
    let fill_w = (inner.width() * (percent as f32 / 100.0).clamp(0.04, 1.0)).max(2.0);
    let fill = Rect::from_min_size(inner.min, Vec2::new(fill_w, inner.height()));
    painter.rect_filled(fill, 4.0, fill_color);

    painter.text(
        body.center(),
        Align2::CENTER_CENTER,
        format!("{}%", percent),
        FontId::monospace(13.0),
        theme.text_primary,
    );
}

/// Vector icons so nothing relies on missing font glyphs.
pub fn draw_icon_close(painter: &Painter, center: Pos2, color: Color32) {
    let d = 3.6;
    let s = Stroke::new(1.3_f32, color);
    painter.line_segment([Pos2::new(center.x - d, center.y - d), Pos2::new(center.x + d, center.y + d)], s);
    painter.line_segment([Pos2::new(center.x + d, center.y - d), Pos2::new(center.x - d, center.y + d)], s);
}

pub fn draw_icon_sliders(painter: &Painter, center: Pos2, color: Color32) {
    let s = Stroke::new(1.2_f32, color);
    for (dy, knob_x) in [(-3.5, 1.8), (0.0, -2.0), (3.5, 0.8)] {
        let y = center.y + dy;
        painter.line_segment([Pos2::new(center.x - 5.0, y), Pos2::new(center.x + 5.0, y)], s);
        painter.circle_filled(Pos2::new(center.x + knob_x, y), 1.6, color);
    }
}

pub fn draw_icon_pin(painter: &Painter, center: Pos2, color: Color32, filled: bool) {
    let s = Stroke::new(1.2_f32, color);
    let head = Rect::from_center_size(Pos2::new(center.x, center.y - 2.2), Vec2::new(6.0, 4.2));
    if filled {
        painter.rect_filled(head, 1.0, color);
    } else {
        painter.rect_stroke(head, 1.0, s, StrokeKind::Inside);
    }
    painter.line_segment([Pos2::new(center.x - 4.0, center.y + 0.6), Pos2::new(center.x + 4.0, center.y + 0.6)], s);
    painter.line_segment([Pos2::new(center.x, center.y + 0.6), Pos2::new(center.x, center.y + 5.2)], s);
}
