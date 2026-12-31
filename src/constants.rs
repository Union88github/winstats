use egui::Color32;

// Translated directly from exelban/stats Kit/constants.swift
pub const POPUP_WIDTH: f32 = 280.0;
pub const POPUP_MARGIN: f32 = 8.0;
pub const POPUP_TOTAL_WIDTH: f32 = POPUP_WIDTH + (POPUP_MARGIN * 2.0);
pub const POPUP_HEADER_HEIGHT: f32 = 42.0;
pub const POPUP_SEPARATOR_HEIGHT: f32 = 26.0;
pub const POPUP_DASHBOARD_HEIGHT: f32 = 120.0;
pub const POPUP_CHART_HEIGHT: f32 = 90.0;
pub const POPUP_PROCESS_HEIGHT: f32 = 22.0;
pub const DEFAULT_PROCESSES_COUNT: usize = 8;

// History capacities matching LineChartData(capacity: 180) and widget historyCount: 60
pub const POPUP_HISTORY_CAP: usize = 180;
pub const WIDGET_HISTORY_CAP: usize = 60;
pub const CONNECTIVITY_HISTORY_CAP: usize = 40;

// Bar widget dimensions
pub const BAR_HEIGHT: f32 = 34.0;
pub const BAR_PAD_X: f32 = 8.0;
pub const BAR_SPACING: f32 = 6.0;
pub const WIDGET_HEIGHT: f32 = 26.0;
pub const WIDGET_MINI_WIDTH: f32 = 42.0;
pub const WIDGET_CHART_WIDTH: f32 = 38.0;
pub const WIDGET_SPEED_WIDTH: f32 = 58.0;
pub const WIDGET_BATTERY_WIDTH: f32 = 46.0;
pub const WIDGET_CLOCK_WIDTH: f32 = 64.0;

// SColor macOS system colors (Kit/types.swift)
pub const SYSTEM_RED: Color32 = Color32::from_rgb(255, 69, 58);
pub const SYSTEM_BLUE: Color32 = Color32::from_rgb(10, 132, 255);
pub const SYSTEM_ORANGE: Color32 = Color32::from_rgb(255, 159, 10);
pub const SYSTEM_GREEN: Color32 = Color32::from_rgb(48, 209, 88);
pub const SYSTEM_TEAL: Color32 = Color32::from_rgb(100, 210, 255);
pub const LIGHT_GRAY: Color32 = Color32::from_rgb(110, 114, 126);

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub bg_bar: Color32,
    pub bg_popup: Color32,
    pub bg_surface: Color32,
    pub bg_hover: Color32,
    pub border: Color32,
    pub separator: Color32,
    pub chart_bg: Color32,
    pub chart_grid: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub track_bg: Color32,
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            bg_bar: Color32::from_rgb(24, 25, 29),
            bg_popup: Color32::from_rgb(30, 31, 36),
            bg_surface: Color32::from_rgb(40, 42, 49),
            bg_hover: Color32::from_rgb(50, 53, 62),
            border: Color32::from_rgb(52, 54, 62),
            separator: Color32::from_rgb(44, 46, 54),
            chart_bg: Color32::from_rgb(23, 24, 29),
            chart_grid: Color32::from_rgb(36, 38, 45),
            text_primary: Color32::from_rgb(238, 240, 245),
            text_secondary: Color32::from_rgb(168, 173, 184),
            text_muted: Color32::from_rgb(122, 127, 138),
            track_bg: Color32::from_rgb(46, 49, 58),
        }
    }

    pub fn light() -> Self {
        Self {
            bg_bar: Color32::from_rgb(242, 244, 248),
            bg_popup: Color32::from_rgb(250, 251, 253),
            bg_surface: Color32::from_rgb(235, 238, 244),
            bg_hover: Color32::from_rgb(225, 229, 238),
            border: Color32::from_rgb(214, 218, 226),
            separator: Color32::from_rgb(226, 230, 237),
            chart_bg: Color32::from_rgb(238, 241, 246),
            chart_grid: Color32::from_rgb(222, 226, 234),
            text_primary: Color32::from_rgb(26, 28, 34),
            text_secondary: Color32::from_rgb(86, 92, 104),
            text_muted: Color32::from_rgb(130, 136, 148),
            track_bg: Color32::from_rgb(222, 226, 234),
        }
    }

    pub fn from_light_mode(light: bool) -> Self {
        if light {
            Self::light()
        } else {
            Self::dark()
        }
    }
}

// Utilization color zones matching exelban/stats default (0.6, 0.8)
pub fn usage_color(fraction: f32) -> Color32 {
    if fraction >= 0.80 {
        SYSTEM_RED
    } else if fraction >= 0.60 {
        SYSTEM_ORANGE
    } else {
        SYSTEM_BLUE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModuleId {
    Cpu,
    Gpu,
    Ram,
    Disk,
    Network,
    Battery,
    Clock,
}

impl ModuleId {
    pub fn title(self) -> &'static str {
        match self {
            ModuleId::Cpu => "CPU",
            ModuleId::Gpu => "GPU",
            ModuleId::Ram => "RAM",
            ModuleId::Disk => "Disk",
            ModuleId::Network => "Network",
            ModuleId::Battery => "Battery",
            ModuleId::Clock => "Clock",
        }
    }
}
