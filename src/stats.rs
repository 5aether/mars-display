use std::fs;
use std::process::Command;
use sysinfo::{Components, System};

#[derive(Clone)]
pub struct WeatherForecast {
    pub date: String,
    pub temp_max: f32,
    pub temp_min: f32,
    pub code: i64,
}

#[derive(Clone)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub cover: Option<Vec<u8>>,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub status: String,
}

#[derive(Clone)]
pub struct Stats {
    pub cpu_name: String,
    pub cpu_pct: f32,
    pub cpu_temp: Option<f32>,
    pub gpu_name: String,
    pub gpu_pct: Option<u32>,
    pub gpu_temp: Option<f32>,
    pub ram_used_gb: String,
    pub ram_free_gb: String,
    pub disk_used_gb: String,
    pub disk_free_gb: String,
    pub time_str: String,
    pub date_str: String,
    pub weather_forecast: Vec<WeatherForecast>,
    pub media: MediaInfo,
    pub os_name: String,
    pub kernel: String,
    pub wm: String,
    pub ram_gb: String,
    pub ram_pct: f32,
    pub disk_gb: String,
    pub disk_pct: f32,
    pub disk_temp: Option<f32>,
    pub weather_temp: Option<f32>,
    pub weather_desc: String,
    pub weather_code: i64,
    pub battery_pct: Option<u8>,
    pub battery_status: String,
    pub ip_addr: String,
    pub net_rx: String,
    pub net_tx: String,
}

pub fn titlecase(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
    }
}

pub fn read_os_name() -> String {
    let content = fs::read_to_string("/etc/os-release").unwrap_or_default();
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("NAME=") {
            return rest.trim_matches('"').to_string();
        }
    }
    "Linux".to_string()
}

pub fn read_kernel() -> String {
    let full = Command::new("uname")
        .arg("-r")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string());
    let parts: Vec<&str> = full.splitn(3, '-').collect();
    if parts.len() <= 1 {
        parts.first().copied().unwrap_or(&full).to_string()
    } else {
        format!("{}-{}", parts[0], parts[1])
    }
}

pub fn read_wm() -> String {
    let raw = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if raw.is_empty() {
        return "Unknown".to_string();
    }
    let name = raw.split(':').last().unwrap_or(&raw);
    titlecase(name)
}

pub fn read_cpu_name(sys: &System) -> String {
    sys.cpus().first().map(|c| c.brand().to_string()).unwrap_or_default()
}

pub fn read_ram_detail() -> (String, String) {
    let content = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mut total_kb: u64 = 0;
    let mut avail_kb: u64 = 0;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        }
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    let used_gb = used_kb as f64 / 1024.0 / 1024.0;
    let free_gb = avail_kb as f64 / 1024.0 / 1024.0;
    (format!("{:.2} GB", used_gb), format!("{:.2} GB", free_gb))
}

pub fn read_disk_bytes() -> (u64, u64) {
    use sysinfo::Disks;
    let disks = Disks::new_with_refreshed_list();
    let mut total: u64 = 0;
    let mut avail: u64 = 0;
    let mut found_root = false;
    for d in disks.iter() {
        if d.mount_point() == std::path::Path::new("/") {
            total = d.total_space();
            avail = d.available_space();
            found_root = true;
            break;
        }
    }
    if !found_root {
        if let Some(d) = disks.iter().max_by_key(|d| d.total_space()) {
            total = d.total_space();
            avail = d.available_space();
        }
    }
    (total, avail)
}

pub fn read_ram() -> (String, f32) {
    let content = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mut total_kb: u64 = 0;
    let mut avail_kb: u64 = 0;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        }
    }
    let used = total_kb.saturating_sub(avail_kb);
    let pct = if total_kb > 0 { used as f32 / total_kb as f32 * 100.0 } else { 0.0 };
    (format!("{:.2} GB", total_kb as f64 / 1024.0 / 1024.0), pct)
}

pub fn read_disk() -> (String, f32) {
    use sysinfo::Disks;
    let disks = Disks::new_with_refreshed_list();
    let mut total: u64 = 0;
    let mut avail: u64 = 0;
    let mut found_root = false;
    for d in disks.iter() {
        if d.mount_point() == std::path::Path::new("/") {
            total = d.total_space();
            avail = d.available_space();
            found_root = true;
            break;
        }
    }
    if !found_root {
        if let Some(d) = disks.iter().max_by_key(|d| d.total_space()) {
            total = d.total_space();
            avail = d.available_space();
        }
    }
    if total == 0 {
        let out = Command::new("lsblk")
            .args(["-bndo", "SIZE"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default();
        total = out.lines().filter_map(|l| l.trim().parse::<u64>().ok()).max().unwrap_or(0);
    }
    let used = total.saturating_sub(avail);
    let pct = if total > 0 { used as f32 / total as f32 * 100.0 } else { 0.0 };
    (format!("{:.2} GB", total as f64 / 1024.0 / 1024.0 / 1024.0), pct)
}

pub fn read_disk_temp() -> Option<f32> {
    for dev in ["/dev/sda", "/dev/sdb", "/dev/nvme0", "/dev/nvme0n1", "/dev/vda"] {
        if let Ok(o) = Command::new("smartctl").args(["-A", dev]).output() {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout);
                for line in s.lines() {
                    let low = line.to_lowercase();
                    if low.contains("temperature") {
                        if let Some(num) = line.split_whitespace().rev().find_map(|w| w.parse::<f32>().ok()) {
                            return Some(num);
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn read_nvidia() -> (String, Option<u32>, Option<f32>) {
    let name = Command::new("nvidia-smi")
        .args(["--query-gpu=name", "--format=csv,noheader"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let mut cmd = Command::new("nvidia-smi");
    cmd.args([
        "--query-gpu=utilization.gpu,temperature.gpu",
        "--format=csv,noheader,nounits",
    ]);
    let out = cmd.output();
    match out {
        Ok(o) if o.status.success() => {
            let s = String::from_utf8_lossy(&o.stdout);
            let parts: Vec<&str> = s.trim().split(',').collect();
            let pct = parts.first().and_then(|v| v.trim().parse::<u32>().ok());
            let temp = parts.get(1).and_then(|v| v.trim().parse::<f32>().ok());
            (name, pct, temp)
        }
        _ => (name, None, None),
    }
}

pub fn read_battery() -> (Option<u8>, String) {
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with("BAT") {
                continue;
            }
            let base = format!("/sys/class/power_supply/{}", name);
            let cap_path = format!("{}/capacity", base);
            let status_path = format!("{}/status", base);
            if let Ok(cap_str) = fs::read_to_string(&cap_path) {
                let pct = cap_str.trim().parse::<u8>().ok();
                let status = fs::read_to_string(&status_path).unwrap_or_default().trim().to_string();
                return (pct, if status.is_empty() { "Unknown".into() } else { status });
            }
        }
    }
    (None, "No battery".into())
}

pub fn read_network() -> String {
    let out = Command::new("hostname")
        .arg("-I")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    if !out.is_empty() {
        return out.split_whitespace().next().unwrap_or("?").to_string();
    }
    let out = Command::new("ip")
        .args(["-4", "addr", "show"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    for line in out.lines() {
        let t = line.trim();
        if t.starts_with("inet ") {
            if let Some(ip) = t.split_whitespace().nth(1) {
                return ip.split('/').next().unwrap_or(ip).to_string();
            }
        }
    }
    "?".to_string()
}

pub fn fmt_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec >= 1024.0 * 1024.0 {
        format!("{:.1} MB/s", bytes_per_sec / 1024.0 / 1024.0)
    } else if bytes_per_sec >= 1024.0 {
        format!("{:.0} KB/s", bytes_per_sec / 1024.0)
    } else {
        format!("{:.0} B/s", bytes_per_sec)
    }
}

static NET_PREV: std::sync::Mutex<Option<(std::time::SystemTime, u64, u64)>> = std::sync::Mutex::new(None);

pub fn read_net_speed() -> (String, String) {
    let mut rx: u64 = 0;
    let mut tx: u64 = 0;
    if let Ok(s) = fs::read_to_string("/proc/net/dev") {
        for line in s.lines().skip(2) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 10 { continue; }
            let iface = parts[0].trim_end_matches(':');
            if iface == "lo" { continue; }
            rx = rx.saturating_add(parts[1].parse::<u64>().unwrap_or(0));
            tx = tx.saturating_add(parts[9].parse::<u64>().unwrap_or(0));
        }
    }
    let now = std::time::SystemTime::now();
    let mut guard = NET_PREV.lock().unwrap();
    let res = if let Some((t, prx, ptx)) = *guard {
        let dt = now.duration_since(t).unwrap_or_default().as_secs_f64();
        if dt > 0.05 {
            let rxs = rx.saturating_sub(prx) as f64 / dt;
            let txs = tx.saturating_sub(ptx) as f64 / dt;
            (fmt_speed(rxs), fmt_speed(txs))
        } else {
            ("—".into(), "—".into())
        }
    } else {
        ("—".into(), "—".into())
    };
    *guard = Some((now, rx, tx));
    res
}

pub fn weather_icon(code: i64) -> &'static str {
    match code {
        0 => "☀",
        1 | 2 | 3 => "⛅",
        45 | 48 => "🌫",
        51..=57 => "🌦",
        61..=67 => "🌧",
        71..=77 => "🌨",
        80..=82 => "🌧",
        85 | 86 => "🌨",
        95 | 96 | 99 => "⛈",
        _ => "—",
    }
}

static WEATHER_CACHE: std::sync::Mutex<Option<(std::time::SystemTime, f32, String, i64)>> = std::sync::Mutex::new(None);

pub fn read_weather(location: &str) -> (Option<f32>, String, i64) {
    let (lat, lon) = if location.contains(',') {
        let parts: Vec<&str> = location.split(',').collect();
        let lat = parts.get(0).and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(41.9);
        let lon = parts.get(1).and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(12.5);
        (lat, lon)
    } else {
        (41.9f32, 12.5f32)
    };

    if let Ok(cache) = WEATHER_CACHE.lock() {
        if let Some((t, temp, desc, code)) = cache.as_ref() {
            if t.elapsed().unwrap_or_default() < std::time::Duration::from_secs(600) {
                return (Some(*temp), desc.clone(), *code);
            }
        }
    }

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code&timezone=auto",
        lat, lon
    );
    let out = Command::new("curl")
        .args(["-s", "--max-time", "8", &url])
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let s = String::from_utf8_lossy(&o.stdout);
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                let temp = v.get("current").and_then(|c| c.get("temperature_2m")).and_then(|t| t.as_f64()).map(|t| t as f32);
                let code = v.get("current").and_then(|c| c.get("weather_code")).and_then(|c| c.as_i64()).unwrap_or(0);
                let desc = weather_code_desc(code);
                if let Some(t) = temp {
                    if let Ok(mut cache) = WEATHER_CACHE.lock() {
                        *cache = Some((std::time::SystemTime::now(), t, desc.clone(), code));
                    }
                    return (Some(t), desc, code);
                }
            }
        }
        _ => {}
    }
    (None, "—".into(), 0)
}

pub fn weather_code_desc(code: i64) -> String {
    match code {
        0 => "Clear".into(),
        1 | 2 | 3 => "Cloudy".into(),
        45 | 48 => "Fog".into(),
        51 | 53 | 55 | 56 | 57 => "Drizzle".into(),
        61 | 63 | 65 | 66 | 67 => "Rain".into(),
        71 | 73 | 75 | 77 => "Snow".into(),
        80 | 81 | 82 => "Showers".into(),
        85 | 86 => "Snow showers".into(),
        95 | 96 | 99 => "Thunder".into(),
        _ => "—".into(),
    }
}

static WEATHER_FORECAST_CACHE: std::sync::Mutex<Option<(std::time::SystemTime, Vec<WeatherForecast>)>> = std::sync::Mutex::new(None);

pub fn read_weather_forecast(days: i32) -> Vec<WeatherForecast> {
    let days = days.clamp(1, 7);
    if let Ok(cache) = WEATHER_FORECAST_CACHE.lock() {
        if let Some((t, fc)) = cache.as_ref() {
            if t.elapsed().unwrap_or_default() < std::time::Duration::from_secs(3600) {
                return fc.iter().take(days as usize).cloned().collect();
            }
        }
    }
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude=41.9&longitude=12.5&daily=temperature_2m_max,temperature_2m_min,weather_code&forecast_days={}&timezone=auto",
        days
    );
    let out = Command::new("curl")
        .args(["-s", "--max-time", "8", &url])
        .output();
    let mut res = Vec::new();
    match out {
        Ok(o) if o.status.success() => {
            let s = String::from_utf8_lossy(&o.stdout);
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                let daily = v.get("daily");
                let dates = daily.and_then(|d| d.get("time")).and_then(|t| t.as_array());
                let maxs = daily.and_then(|d| d.get("temperature_2m_max")).and_then(|t| t.as_array());
                let mins = daily.and_then(|d| d.get("temperature_2m_min")).and_then(|t| t.as_array());
                let codes = daily.and_then(|d| d.get("weather_code")).and_then(|t| t.as_array());
                if let (Some(ds), Some(mx), Some(mn), Some(cd)) = (dates, maxs, mins, codes) {
                    for i in 0..ds.len() {
                        let date = ds.get(i).and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let tmax = mx.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
                        let tmin = mn.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
                        let code = cd.get(i).and_then(|x| x.as_i64()).unwrap_or(0);
                        res.push(WeatherForecast { date, temp_max: tmax, temp_min: tmin, code });
                    }
                }
            }
        }
        _ => {}
    }
    if !res.is_empty() {
        if let Ok(mut cache) = WEATHER_FORECAST_CACHE.lock() {
            *cache = Some((std::time::SystemTime::now(), res.clone()));
        }
    }
    res
}

static CPU_HIST: std::sync::Mutex<std::collections::VecDeque<f32>> = std::sync::Mutex::new(std::collections::VecDeque::new());
static RAM_HIST: std::sync::Mutex<std::collections::VecDeque<f32>> = std::sync::Mutex::new(std::collections::VecDeque::new());
const HIST_CAP: usize = 60;

pub fn cpu_history() -> Vec<f32> {
    CPU_HIST.lock().unwrap().iter().copied().collect()
}
pub fn ram_history() -> Vec<f32> {
    RAM_HIST.lock().unwrap().iter().copied().collect()
}

static MEDIA_CACHE: std::sync::Mutex<Option<(String, Vec<u8>)>> = std::sync::Mutex::new(None);

pub fn read_media() -> MediaInfo {
    let out = Command::new("playerctl")
        .args(["metadata", "--format", "{{title}}\t{{artist}}\t{{mpris:artUrl}}\t{{position}}\t{{mpris:length}}\t{{status}}"])
        .output();
    let mut title = String::new();
    let mut artist = String::new();
    let mut art_url = String::new();
    let mut pos: i64 = 0;
    let mut dur: i64 = 0;
    let mut status = String::new();
    if let Ok(o) = out {
        if o.status.success() {
            let s = String::from_utf8_lossy(&o.stdout);
            let parts: Vec<&str> = s.trim().split('\t').collect();
            title = parts.get(0).unwrap_or(&"").to_string();
            artist = parts.get(1).unwrap_or(&"").to_string();
            art_url = parts.get(2).unwrap_or(&"").to_string();
            pos = parts.get(3).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0) / 1000;
            dur = parts.get(4).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0) / 1000;
            status = parts.get(5).unwrap_or(&"").to_string();
        }
    }
    let mut cover = None;
    if !art_url.is_empty() {
        let mut cached = MEDIA_CACHE.lock().unwrap();
        let need_load = cached.as_ref().map(|(u, _)| u != &art_url).unwrap_or(true);
        if need_load {
            let bytes = if let Some(path) = art_url.strip_prefix("file://") {
                fs::read(path).ok()
            } else {
                let tmp = "/tmp/mars-cover.bin".to_string();
                let _ = Command::new("curl").args(["-s", "-L", "--max-time", "8", "-o", &tmp, &art_url]).output();
                fs::read(&tmp).ok()
            };
            if let Some(b) = bytes {
                *cached = Some((art_url.clone(), b.clone()));
                cover = Some(b);
            } else {
                *cached = None;
            }
        } else if let Some((_, b)) = cached.as_ref() {
            cover = Some(b.clone());
        }
    }
    MediaInfo { title, artist, cover, position_ms: pos, duration_ms: dur, status }
}

static STATS_CACHE: std::sync::Mutex<Option<(std::time::Instant, Stats)>> = std::sync::Mutex::new(None);

pub fn read_stats(sys: &mut System, components: &mut Components, weather_location: &str) -> Stats {
    if let Ok(guard) = STATS_CACHE.lock() {
        if let Some((t, s)) = guard.as_ref() {
            if t.elapsed() < std::time::Duration::from_millis(1000) {
                return s.clone();
            }
        }
    }
    sys.refresh_cpu_all();
    sys.refresh_cpu_usage();
    components.refresh(false);

    let cpu_name = read_cpu_name(sys);
    let cpu_pct = sys.global_cpu_usage();
    let cpu_temp = components.iter().find_map(|c| {
        let l = c.label().to_lowercase();
        if l.contains("tctl") || l.contains("tdie") || l.contains("package") || l.contains("cpu") {
            c.temperature()
        } else {
            None
        }
    });
    let (gpu_name, gpu_pct, gpu_temp) = read_nvidia();
    let (battery_pct, battery_status) = read_battery();
    let (weather_temp, weather_desc, weather_code) = read_weather(weather_location);
    let (ram_str, ram_pct) = read_ram();
    let (disk_str, disk_pct) = read_disk();
    let (ram_used, ram_free) = read_ram_detail();
    let (disk_total_bytes, disk_avail_bytes) = read_disk_bytes();
    let disk_used_gb = format!("{:.2} GB", (disk_total_bytes.saturating_sub(disk_avail_bytes)) as f64 / 1024.0 / 1024.0 / 1024.0);
    let disk_free_gb = format!("{:.2} GB", disk_avail_bytes as f64 / 1024.0 / 1024.0 / 1024.0);
    let ip_addr = read_network();
    let (net_rx, net_tx) = read_net_speed();
    let disk_temp = read_disk_temp();
    let weather_forecast = read_weather_forecast(7);
    let media = read_media();
    let now = chrono::Local::now();
    let time_str = now.format("%H:%M").to_string();
    let date_str = now.format("%a %d %b").to_string();

    if let Ok(mut h) = CPU_HIST.lock() {
        h.push_back(cpu_pct);
        while h.len() > HIST_CAP { h.pop_front(); }
    }
    if let Ok(mut h) = RAM_HIST.lock() {
        h.push_back(ram_pct);
        while h.len() > HIST_CAP { h.pop_front(); }
    }

    let stats = Stats {
        cpu_name,
        cpu_pct,
        cpu_temp,
        gpu_name,
        gpu_pct,
        gpu_temp,
        ram_used_gb: ram_used,
        ram_free_gb: ram_free,
        disk_used_gb,
        disk_free_gb,
        time_str,
        date_str,
        weather_forecast,
        media,
        os_name: read_os_name(),
        kernel: read_kernel(),
        wm: read_wm(),
        ram_gb: ram_str,
        ram_pct,
        disk_gb: disk_str,
        disk_pct,
        disk_temp,
        weather_temp,
        weather_desc,
        weather_code,
        battery_pct,
        battery_status,
        ip_addr,
        net_rx,
        net_tx,
    };
    if let Ok(mut guard) = STATS_CACHE.lock() {
        *guard = Some((std::time::Instant::now(), stats.clone()));
    }
    stats
}
