use ab_glyph::FontRef;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum ModuleKind {
    Container,
    Label,
    CpuName,
    CpuUsage,
    CpuTemp,
    GpuName,
    GpuUsage,
    GpuTemp,
    RamUsage,
    RamSpace,
    DiskUsage,
    DiskSpace,
    Weather,
    WeatherIcon,
    WeatherTemp,
    WeatherDesc,
    WeatherForecast,
    Clock,
    Date,
    MediaPlayer,
    MediaCover,
    MediaTitle,
    MediaArtist,
    MediaSeekbar,
    Image,
    Video,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleConfig {
    pub id: String,
    pub kind: ModuleKind,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub radius: i32,
    pub fill: [u8; 4],
    pub inner_fill: [u8; 4],
    pub font: String,
    pub font_size: f32,
    pub color: [u8; 4],
    pub label: String,
    #[serde(default)]
    pub blur: f32,
    #[serde(default)]
    pub border_width: f32,
    #[serde(default = "default_border_color")]
    pub border_color: [u8; 4],
    #[serde(default)]
    pub weather_show_forecast: bool,
    #[serde(default = "default_forecast_days")]
    pub weather_forecast_days: i32,
    #[serde(default = "default_true")]
    pub media_show_cover: bool,
    #[serde(default = "default_true")]
    pub media_show_seekbar: bool,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub gradient: bool,
    #[serde(default = "default_80")]
    pub gradient_top: u8,
    #[serde(default = "default_80")]
    pub gradient_bot: u8,
    #[serde(default = "default_6")]
    pub seekbar_thickness: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub font_regular: Option<String>,
    #[serde(default)]
    pub font_bold: Option<String>,
    #[serde(default)]
    pub font_light: Option<String>,
    pub modules: Vec<ModuleConfig>,
    #[serde(default = "default_true")]
    pub gradient: bool,
    #[serde(default = "default_80")]
    pub gradient_alpha_top: u8,
    #[serde(default = "default_80")]
    pub gradient_alpha_bot: u8,
}

fn default_true() -> bool { true }
fn default_forecast_days() -> i32 { 3 }
fn default_80() -> u8 { 80 }
fn default_6() -> i32 { 6 }
fn default_border_color() -> [u8; 4] { [255, 255, 255, 80] }

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            background: None,
            font_regular: resolve_font("Regular"),
            font_bold: resolve_font("Bold"),
            font_light: resolve_font("Light"),
            modules: Vec::new(),
            gradient: true,
            gradient_alpha_top: 80,
            gradient_alpha_bot: 80,
        }
    }
}

pub fn config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config").join("mars")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn resolve_font(weight: &str) -> Option<String> {
    let pattern = match weight {
        "Bold" => "sans:weight=bold",
        "Light" => "sans:weight=light",
        _ => "sans",
    };
    match Command::new("fc-match").args(["-f", "%{file}", pattern]).env_remove("LD_LIBRARY_PATH").output() {
        Ok(out) => {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() && std::path::Path::new(&p).exists() {
                    return Some(p);
                }
            }
        }
        Err(_) => {}
    }
    None
}

pub fn load_fonts(cfg: &AppConfig) -> (FontRef<'static>, FontRef<'static>, FontRef<'static>) {
    let load = |p: &Option<String>, fallback_weight: &str| -> FontRef<'static> {
        if let Some(path) = p {
            if let Ok(bytes) = std::fs::read(path) {
                let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
                if let Ok(f) = FontRef::try_from_slice(bytes) {
                    return f;
                }
            }
        }
        if let Some(path) = resolve_font(fallback_weight) {
            if let Ok(bytes) = std::fs::read(&path) {
                let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
                if let Ok(f) = FontRef::try_from_slice(bytes) {
                    return f;
                }
            }
        }
        panic!("no usable font found");
    };
    let regular = load(&cfg.font_regular, "Regular");
    let bold = load(&cfg.font_bold, "Bold");
    let light = load(&cfg.font_light, "Light");
    (bold, regular, light)
}

pub fn load_config() -> AppConfig {
    let p = config_path();
    if let Ok(s) = fs::read_to_string(&p) {
        if let Ok(mut c) = serde_json::from_str::<AppConfig>(&s) {
            if c.font_regular.is_none() { c.font_regular = resolve_font("Regular"); }
            if c.font_bold.is_none() { c.font_bold = resolve_font("Bold"); }
            if c.font_light.is_none() { c.font_light = resolve_font("Light"); }
            return c;
        }
    }
    let cfg = AppConfig::default();
    let _ = save_config(&cfg);
    cfg
}

pub fn save_config(cfg: &AppConfig) -> std::io::Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let s = serde_json::to_string_pretty(cfg).unwrap();
    fs::write(config_path(), s)
}
