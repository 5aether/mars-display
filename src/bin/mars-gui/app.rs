use eframe::egui;
use mars::*;
use std::sync::mpsc;

pub fn list_system_fonts() -> Vec<String> {
    let out = std::process::Command::new("fc-list")
        .args(["-f", "%{file}\n"])
        .env_remove("LD_LIBRARY_PATH")
        .output();
    let mut set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    if let Ok(o) = out {
        if o.status.success() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                let p = line.trim().to_string();
                if !p.is_empty() && std::path::Path::new(&p).exists() {
                    set.insert(p);
                }
            }
        }
    }
    set.into_iter().collect()
}

pub struct EditorApp {
    pub cfg: AppConfig,
    pub selected: Option<usize>,
    pub show_add: bool,
    pub wallpaper_tex: Option<egui::TextureHandle>,
    pub wallpaper_path: Option<String>,
    pub wallpaper_dirty: bool,
    pub status: String,
    pub drag: Option<(usize, egui::Vec2)>,
    pub resize: Option<(usize, bool, bool, bool, bool, i32, i32, i32, i32)>,
    pub bg_pick_rx: Option<mpsc::Receiver<Option<std::path::PathBuf>>>,
    pub picking_bg: bool,
    pub font_list: Vec<String>,
    pub preview_textures: std::collections::HashMap<String, (egui::TextureHandle, std::time::Instant)>,
}

impl EditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        if let Some(path) = resolve_font("Regular") {
            if let Ok(bytes) = std::fs::read(&path) {
                fonts.font_data.insert("sys".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
                for f in fonts.families.values_mut() {
                    f.insert(0, "sys".into());
                }
            }
        }
        cc.egui_ctx.set_fonts(fonts);
        let mut style = (*cc.egui_ctx.style_of(egui::Theme::Dark)).clone();
        style.visuals.window_corner_radius = egui::CornerRadius::same(12);
        style.visuals.menu_corner_radius = egui::CornerRadius::same(10);
        style.spacing.item_spacing = egui::vec2(12.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 8.0);
        style.spacing.window_margin = egui::Margin::same(12);
        cc.egui_ctx.set_global_style(style);

        let cfg = load_config();
        Self {
            cfg,
            selected: None,
            show_add: false,
            wallpaper_tex: None,
            wallpaper_path: None,
            wallpaper_dirty: true,
            status: "Ready".into(),
            drag: None,
            resize: None,
            bg_pick_rx: None,
            picking_bg: false,
            font_list: list_system_fonts(),
            preview_textures: std::collections::HashMap::new(),
        }
    }

    pub fn z_order_indices(&self) -> Vec<usize> {
        let mut top: Vec<usize> = self.cfg.modules.iter().enumerate().filter(|(_, m)| !matches!(m.kind, ModuleKind::Container)).map(|(i, _)| i).collect();
        let mut bot: Vec<usize> = self.cfg.modules.iter().enumerate().filter(|(_, m)| matches!(m.kind, ModuleKind::Container)).map(|(i, _)| i).collect();
        top.reverse();
        bot.reverse();
        top.extend(bot);
        top
    }

    pub fn add_module(&mut self, kind: ModuleKind) {
        let id = format!("{:?}", kind).to_lowercase();
        let m = ModuleConfig {
            id: id.clone(),
            x: 40,
            y: 40,
            w: if matches!(kind, ModuleKind::MediaPlayer | ModuleKind::Image | ModuleKind::Video) { 200 } else if matches!(kind, ModuleKind::WeatherIcon | ModuleKind::WeatherTemp | ModuleKind::WeatherDesc | ModuleKind::MediaTitle | ModuleKind::MediaArtist | ModuleKind::MediaSeekbar | ModuleKind::Label | ModuleKind::CpuName | ModuleKind::CpuUsage | ModuleKind::CpuTemp | ModuleKind::GpuName | ModuleKind::GpuUsage | ModuleKind::GpuTemp | ModuleKind::RamUsage | ModuleKind::RamSpace | ModuleKind::DiskUsage | ModuleKind::DiskSpace | ModuleKind::Weather | ModuleKind::Clock | ModuleKind::Date) { 120 } else if matches!(kind, ModuleKind::MediaCover | ModuleKind::WeatherForecast) { 120 } else { 300 },
            h: if matches!(kind, ModuleKind::MediaPlayer) { 220 } else if matches!(kind, ModuleKind::Image | ModuleKind::Video | ModuleKind::MediaCover) { 120 } else if matches!(kind, ModuleKind::WeatherForecast) { 80 } else if matches!(kind, ModuleKind::MediaTitle | ModuleKind::MediaArtist | ModuleKind::MediaSeekbar) { 30 } else if matches!(kind, ModuleKind::WeatherIcon | ModuleKind::WeatherTemp | ModuleKind::WeatherDesc | ModuleKind::Label | ModuleKind::CpuName | ModuleKind::CpuUsage | ModuleKind::CpuTemp | ModuleKind::GpuName | ModuleKind::GpuUsage | ModuleKind::GpuTemp | ModuleKind::RamUsage | ModuleKind::RamSpace | ModuleKind::DiskUsage | ModuleKind::DiskSpace | ModuleKind::Weather | ModuleKind::Clock | ModuleKind::Date) { 40 } else { 150 },
            kind,
            radius: 16,
            fill: [18, 18, 18, 180],
            inner_fill: [26, 26, 26, 180],
            font: "bold".into(),
            font_size: 24.0,
            color: [255, 255, 255, 255],
            label: id.clone(),
            blur: 0.0,
            border_width: 0.0,
            border_color: [255, 255, 255, 80],
            weather_show_forecast: false,
            weather_forecast_days: 3,
            media_show_cover: true,
            media_show_seekbar: true,
            source: None,
            gradient: false,
            gradient_top: 80,
            gradient_bot: 80,
            seekbar_thickness: 6,
        };
        self.cfg.modules.push(m);
        self.selected = Some(self.cfg.modules.len() - 1);
    }

    pub fn poll_bg_pick(&mut self) {
        if let Some(rx) = &self.bg_pick_rx {
            if let Ok(res) = rx.try_recv() {
                match res {
                    Some(path) => {
                        self.cfg.background = Some(path.display().to_string());
                        self.status = "Background selected".into();
                    }
                    None => {
                        self.status = "Background selection cancelled".into();
                    }
                }
                self.bg_pick_rx = None;
                self.picking_bg = false;
            }
        }
    }

    pub fn start_bg_pick(&mut self) {
        if self.picking_bg {
            return;
        }
        self.picking_bg = true;
        self.status = "Opening file picker…".into();
        let (tx, rx) = mpsc::channel();
        self.bg_pick_rx = Some(rx);
        std::thread::spawn(move || {
            let path = rfd::FileDialog::new()
                .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                .add_filter("Videos", &["mp4", "mkv", "webm", "mov", "avi"])
                .add_filter("All", &["png", "jpg", "jpeg", "webp", "mp4", "mkv", "webm", "mov", "avi"])
                .pick_file();
            let _ = tx.send(path);
        });
    }
}
