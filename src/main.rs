use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use chrono::Local;
use image::{Rgba, RgbaImage};
use imageproc::drawing::draw_text_mut;
use jpeg_encoder::{ColorType, Encoder};
use rusb::{Context, DeviceHandle, UsbContext};
use std::process::Command;
use std::time::Duration;
use sysinfo::{Components, System};

const VID: u16 = 0x33c3;
const PID: u16 = 0xf101;
const EP_OUT: u8 = 0x02;
const EP_IN: u8 = 0x81;
const W: u32     = 360;
const H: u32     = 960;
const MAGIC: u32 = 0xa1c62b01;
const TIMEOUT: Duration = Duration::from_secs(5);

const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/Comfortaa-Bold.ttf");
const FONT_REG: &[u8] = include_bytes!("../assets/fonts/Comfortaa-Regular.ttf");
const FONT_LIGHT: &[u8] = include_bytes!("../assets/fonts/Comfortaa-Light.ttf");
const WALLPAPER: &[u8] = include_bytes!("../assets/wallpaper.jpg");

// ── colori ────────────────────────────────────────────────────────────────────

const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
const ACCENT: Rgba<u8> = Rgba([130, 210, 255, 255]);
const GRAY: Rgba<u8> = Rgba([170, 170, 190, 210]);

// ── USB ───────────────────────────────────────────────────────────────────────

fn open_device(ctx: &Context) -> rusb::Result<DeviceHandle<Context>> {
    let handle = ctx
        .open_device_with_vid_pid(VID, PID)
        .ok_or(rusb::Error::NotFound)?;
    for iface in 0..2u8 {
        if let Ok(true) = handle.kernel_driver_active(iface) {
            let _ = handle.detach_kernel_driver(iface);
        }
    }
    handle.claim_interface(0)?;
    println!("Display connesso  {}x{}", W, H);
    Ok(handle)
}

fn build_header(jpeg_size: u32) -> [u8; 20] {
    let mut h = [0u8; 20];
    h[0..4].copy_from_slice(&MAGIC.to_le_bytes());
    h[4..6].copy_from_slice(&0u16.to_le_bytes());
    h[6..8].copy_from_slice(&(W as u16).to_le_bytes());
    h[8..12].copy_from_slice(&MAGIC.to_le_bytes());
    h[12..16].copy_from_slice(&jpeg_size.to_le_bytes());
    h[16..20].copy_from_slice(&0u32.to_le_bytes());
    h
}

fn send_frame(handle: &DeviceHandle<Context>, jpeg: &[u8]) -> rusb::Result<()> {
    handle.write_bulk(EP_OUT, &build_header(jpeg.len() as u32), TIMEOUT)?;
    for chunk in jpeg.chunks(16 * 1024) {
        handle.write_bulk(EP_OUT, chunk, TIMEOUT)?;
    }
    let mut buf = [0u8; 64];
    let _ = handle.read_bulk(EP_IN, &mut buf, Duration::from_millis(200));
    Ok(())
}

// ── testo helpers ─────────────────────────────────────────────────────────────

fn text_width(font: &FontRef, scale: PxScale, text: &str) -> f32 {
    let sf = font.as_scaled(scale);
    let mut w = 0.0f32;
    for c in text.chars() {
        w += sf.h_advance(font.glyph_id(c));
    }
    w
}

// ── bubble (rettangolo con angoli arrotondati, sfondo semitrasparente) ─────────

/// Mescola `over` su `base` usando l'alpha di `over`
#[inline]
fn blend(base: u8, over: u8, alpha: u8) -> u8 {
    let a = alpha as u32;
    ((base as u32 * (255 - a) + over as u32 * a) / 255) as u8
}

/// Disegna una bolla con angoli arrotondati.
/// `bx, by` = angolo top-left, `bw, bh` = dimensioni, `r` = raggio angoli.
/// `fill` = colore di sfondo (usa il suo alpha per il blending).
fn draw_bubble(img: &mut RgbaImage, bx: i32, by: i32, bw: i32, bh: i32, r: i32, fill: Rgba<u8>) {
    let alpha = fill[3];
    let fr = fill[0];
    let fg = fill[1];
    let fb = fill[2];

    for dy in 0..bh {
        for dx in 0..bw {
            let px_x = bx + dx;
            let px_y = by + dy;
            if px_x < 0 || px_y < 0 || px_x >= W as i32 || px_y >= H as i32 {
                continue;
            }
            // controlla se il pixel è dentro la bolla arrotondata
            let inside = in_rounded_rect(dx, dy, bw, bh, r);
            if inside {
                let p = img.get_pixel_mut(px_x as u32, px_y as u32);
                p[0] = blend(p[0], fr, alpha);
                p[1] = blend(p[1], fg, alpha);
                p[2] = blend(p[2], fb, alpha);
            }
        }
    }
}

/// Restituisce true se (dx, dy) è dentro un rettangolo bw×bh con angoli di raggio r
fn in_rounded_rect(dx: i32, dy: i32, bw: i32, bh: i32, r: i32) -> bool {
    if dx < 0 || dy < 0 || dx >= bw || dy >= bh {
        return false;
    }
    // zona interna sicura (non angoli)
    if dx >= r && dx < bw - r {
        return true;
    }
    if dy >= r && dy < bh - r {
        return true;
    }
    // quattro angoli
    let (cx, cy) = if dx < r && dy < r {
        (r, r)
    } else if dx >= bw - r && dy < r {
        (bw - r - 1, r)
    } else if dx < r && dy >= bh - r {
        (r, bh - r - 1)
    } else {
        (bw - r - 1, bh - r - 1)
    };
    let ddx = dx - cx;
    let ddy = dy - cy;
    ddx * ddx + ddy * ddy <= r * r
}

// ── gradient overlay ──────────────────────────────────────────────────────────

fn apply_gradient(img: &mut RgbaImage, start_y: u32, end_y: u32, alpha_top: u8, alpha_bot: u8) {
    let range = (end_y - start_y) as f32;
    for y in start_y..end_y.min(H) {
        let t = (y - start_y) as f32 / range;
        let a = (alpha_top as f32 + t * (alpha_bot as f32 - alpha_top as f32)) as u8;
        for x in 0..W {
            let px = img.get_pixel_mut(x, y);
            let inv = 255 - a;
            px[0] = ((px[0] as u32 * inv as u32) / 255) as u8;
            px[1] = ((px[1] as u32 * inv as u32) / 255) as u8;
            px[2] = ((px[2] as u32 * inv as u32) / 255) as u8;
        }
    }
}

// ── stats ─────────────────────────────────────────────────────────────────────

struct Stats {
    cpu_pct: f32,
    cpu_temp: Option<f32>,
    gpu_pct: Option<u32>,
    gpu_temp: Option<f32>,
    os_name: String,
    kernel: String,
    wm: String,
    ram_gb: String,
    disk_gb: String,
}

fn titlecase(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
    }
}

fn read_os_name() -> String {
    let content = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("NAME=") {
            return rest.trim_matches('"').to_string();
        }
    }
    "Linux".to_string()
}

fn read_kernel() -> String {
    let full = Command::new("uname")
        .arg("-r")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string());
    // prende solo "MAJOR.MINOR.PATCH-SUBLEVEL" scartando il suffisso distro
    let parts: Vec<&str> = full.splitn(3, '-').collect();
    match parts.len() {
        0 => full,
        1 => parts[0].to_string(),
        _ => format!("{}-{}", parts[0], parts[1]),
    }
}

fn read_wm() -> String {
    let raw = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if raw.is_empty() {
        return "Unknown".to_string();
    }
    let name = raw.split(':').last().unwrap_or(&raw);
    titlecase(name)
}

fn read_ram() -> String {
    let content = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb: u64 = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            return format!("{:.2} GB", kb as f64 / 1024.0 / 1024.0);
        }
    }
    "? GB".to_string()
}

fn read_disk() -> String {
    let out = Command::new("lsblk")
        .args(["-bndo", "SIZE"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let total: u64 = out
        .lines()
        .filter_map(|l| l.trim().parse::<u64>().ok())
        .sum();
    format!("{:.2} GB", total as f64 / 1024.0 / 1024.0 / 1024.0)
}

fn read_nvidia() -> (Option<u32>, Option<f32>) {
    let out = Command::new("nvidia-smi")
        .args([
            "--query-gpu=utilization.gpu,temperature.gpu",
            "--format=csv,noheader,nounits",
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let s = String::from_utf8_lossy(&o.stdout);
            let parts: Vec<&str> = s.trim().split(',').collect();
            let pct = parts.first().and_then(|v| v.trim().parse::<u32>().ok());
            let temp = parts.get(1).and_then(|v| v.trim().parse::<f32>().ok());
            (pct, temp)
        }
        _ => (None, None),
    }
}

fn read_stats(sys: &mut System, components: &mut Components) -> Stats {
    sys.refresh_cpu_usage();
    components.refresh(false); // false = mantieni componenti non aggiornati invece di rimuoverli

    let cpu_pct = sys.global_cpu_usage();
    // In sysinfo 0.39 temperature() ritorna Option<f32>
    let cpu_temp = components.iter().find_map(|c| {
        let l = c.label().to_lowercase();
        if l.contains("tctl") || l.contains("tdie") || l.contains("package") || l.contains("cpu") {
            c.temperature() // già Option<f32>, find_map lo unwrappa
        } else {
            None
        }
    });
    let (gpu_pct, gpu_temp) = read_nvidia();

    Stats {
        cpu_pct,
        cpu_temp,
        gpu_pct,
        gpu_temp,
        os_name: read_os_name(),
        kernel:  read_kernel(),
        wm:      read_wm(),
        ram_gb:  read_ram(),
        disk_gb: read_disk(),
    }
}

// ── render ────────────────────────────────────────────────────────────────────

// colore bolla: nero con alpha 160  (~63% opaco)
const BUBBLE: Rgba<u8> = Rgba([18, 18, 18, 160]);
const BUBBLE_INNER: Rgba<u8> = Rgba([26, 26, 26, 170]);

fn render_frame(
    wallpaper: &RgbaImage,
    stats: &Stats,
    font_bold: &FontRef,
    font_reg: &FontRef,
    font_light: &FontRef,
) -> Vec<u8> {
    let mut img = wallpaper.clone();
    apply_gradient(&mut img, 0, H, 80, 80);

    let now = Local::now();
    let sh = Rgba([0u8, 0, 0, 160]);

    // ── dimensioni fisse ────────────────────────────────────────────
    // spostamento a destra rispetto al centro simmetrico
    let shift_x: i32 = 0;

    // larghezza bolla: 314px → pad_x = (360-314)/2 = 23px per lato
    let bw:    i32 = 314;
    let pad_x: i32 = (W as i32 - bw) / 2 + shift_x;

    let gap_y: i32 = 12;

    // altezze bolle
    // b1: label(24) + spacing + ora(94px ascent≈70) + spacing + data(34) + pad
    //   = 14 + 24 + 8 + 78 + 10 + 40 + 16 = 190
    let b1_h: i32 = 190;
    // b2: label + 2 pill
    //   = 14 + 24 + 10 + 90 + 14 = 152
    let b2_h: i32 = 152;
    // b3: label + os_name + 2 pill kernel/wm
    //   = 14 + 24 + 8 + 50 + 10 + 96 + 14 = 216
    let b3_h: i32 = 216;
    // b4: label + 2 pill ram/disk
    //   = 14 + 24 + 10 + 90 + 14 = 152
    let b4_h: i32 = 152;

    // altezza totale dell'insieme bolle
    let total_h = b1_h + gap_y + b2_h + gap_y + b3_h + gap_y + b4_h;
    // Y di partenza per centrare verticalmente
    let start_y: i32 = (H as i32 - total_h) / 2;

    // pill interne: due affiancate dentro la bolla
    let pill_gap: i32 = 8;
    let pill_w: i32 = (bw - pill_gap * 3) / 2; // margine interno 8px per lato
    let pill_l_x: i32 = pad_x + pill_gap;
    let pill_r_x: i32 = pill_l_x + pill_w + pill_gap;

    // helper: disegna testo centrato nella pill (cx = centro X pill)
    // ──────────────────────────────────────────────────────────────

    // ══════════════════════════════════════════════════════════════
    //  BOLLA 1 — TIME & DATE
    // ══════════════════════════════════════════════════════════════
    let b1_y = start_y;
    draw_bubble(&mut img, pad_x, b1_y, bw, b1_h, 28, BUBBLE);

    let bcx = pad_x + bw / 2; // centro X della bolla

    // label "Time & Date"
    {
        let tw = text_width(font_light, PxScale::from(24.0), "Time & Date");
        let tx = bcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            b1_y + 14 + 2,
            PxScale::from(24.0),
            font_light,
            "Time & Date",
        );
        draw_text_mut(
            &mut img,
            GRAY,
            tx,
            b1_y + 14,
            PxScale::from(24.0),
            font_light,
            "Time & Date",
        );
    }

    // ora grande — font 72pt
    let time_str = now.format("%-I:%M %P").to_string();
    {
        let scale = PxScale::from(62.0);
        let tw = text_width(font_bold, scale, &time_str);
        let tx = bcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            b1_y + 48 + 2,
            scale,
            font_bold,
            &time_str,
        );
        draw_text_mut(&mut img, WHITE, tx, b1_y + 48, scale, font_bold, &time_str);
    }

    // data
    let date_str = now.format("%a %-d %B").to_string();
    {
        let scale = PxScale::from(32.0);
        let tw = text_width(font_bold, scale, &date_str);
        let tx = bcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            b1_y + 132 + 2,
            scale,
            font_bold,
            &date_str,
        );
        draw_text_mut(&mut img, WHITE, tx, b1_y + 132, scale, font_bold, &date_str);
    }

    // ══════════════════════════════════════════════════════════════
    //  BOLLA 2 — STATS
    // ══════════════════════════════════════════════════════════════
    let b2_y = b1_y + b1_h + gap_y;
    draw_bubble(&mut img, pad_x, b2_y, bw, b2_h, 28, BUBBLE);

    {
        let tw = text_width(font_light, PxScale::from(24.0), "Stats");
        let tx = bcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            b2_y + 14 + 2,
            PxScale::from(24.0),
            font_light,
            "Stats",
        );
        draw_text_mut(
            &mut img,
            GRAY,
            tx,
            b2_y + 14,
            PxScale::from(24.0),
            font_light,
            "Stats",
        );
    }

    let cpu_val = match stats.cpu_temp {
        Some(t) => format!("{}%  {}°C", stats.cpu_pct as u32, t as u32),
        None => format!("{}%", stats.cpu_pct as u32),
    };
    let gpu_val = match (stats.gpu_pct, stats.gpu_temp) {
        (Some(p), Some(t)) => format!("{}%  {}°C", p, t as u32),
        (Some(p), None) => format!("{}%", p),
        (None, Some(t)) => format!("{}°C", t as u32),
        (None, None) => "—".to_string(),
    };

    let pill_h = 90i32;
    let pill_y = b2_y + 48;
    draw_bubble(&mut img, pill_l_x, pill_y, pill_w, pill_h, 20, BUBBLE_INNER);
    draw_bubble(&mut img, pill_r_x, pill_y, pill_w, pill_h, 20, BUBBLE_INNER);

    // CPU pill
    let lcx = pill_l_x + pill_w / 2;
    {
        let tw = text_width(font_reg, PxScale::from(26.0), "CPU:");
        let tx = lcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            pill_y + 8 + 2,
            PxScale::from(26.0),
            font_reg,
            "CPU:",
        );
        draw_text_mut(
            &mut img,
            ACCENT,
            tx,
            pill_y + 8,
            PxScale::from(26.0),
            font_reg,
            "CPU:",
        );
    }
    {
        let tw = text_width(font_bold, PxScale::from(26.0), &cpu_val);
        let tx = lcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            pill_y + 44 + 2,
            PxScale::from(26.0),
            font_bold,
            &cpu_val,
        );
        draw_text_mut(
            &mut img,
            WHITE,
            tx,
            pill_y + 44,
            PxScale::from(26.0),
            font_bold,
            &cpu_val,
        );
    }

    // GPU pill
    let rcx_p = pill_r_x + pill_w / 2;
    {
        let tw = text_width(font_reg, PxScale::from(26.0), "GPU:");
        let tx = rcx_p - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            pill_y + 8 + 2,
            PxScale::from(26.0),
            font_reg,
            "GPU:",
        );
        draw_text_mut(
            &mut img,
            ACCENT,
            tx,
            pill_y + 8,
            PxScale::from(26.0),
            font_reg,
            "GPU:",
        );
    }
    {
        let tw = text_width(font_bold, PxScale::from(26.0), &gpu_val);
        let tx = rcx_p - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            pill_y + 44 + 2,
            PxScale::from(26.0),
            font_bold,
            &gpu_val,
        );
        draw_text_mut(
            &mut img,
            WHITE,
            tx,
            pill_y + 44,
            PxScale::from(26.0),
            font_bold,
            &gpu_val,
        );
    }

    // ══════════════════════════════════════════════════════════════
    //  BOLLA 3 — OS
    // ══════════════════════════════════════════════════════════════
    let b3_y = b2_y + b2_h + gap_y;
    draw_bubble(&mut img, pad_x, b3_y, bw, b3_h, 28, BUBBLE);

    {
        let tw = text_width(font_light, PxScale::from(24.0), "OS");
        let tx = bcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            b3_y + 14 + 2,
            PxScale::from(24.0),
            font_light,
            "OS",
        );
        draw_text_mut(
            &mut img,
            GRAY,
            tx,
            b3_y + 14,
            PxScale::from(24.0),
            font_light,
            "OS",
        );
    }
    {
        let scale = PxScale::from(40.0);
        let tw = text_width(font_bold, scale, &stats.os_name);
        let tx = bcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            b3_y + 44 + 2,
            scale,
            font_bold,
            &stats.os_name,
        );
        draw_text_mut(
            &mut img,
            WHITE,
            tx,
            b3_y + 44,
            scale,
            font_bold,
            &stats.os_name,
        );
    }

    let p2_h = 96i32;
    let p2_y = b3_y + 106;
    draw_bubble(&mut img, pill_l_x, p2_y, pill_w, p2_h, 20, BUBBLE_INNER);
    draw_bubble(&mut img, pill_r_x, p2_y, pill_w, p2_h, 20, BUBBLE_INNER);

    // Kernel pill
    {
        let tw = text_width(font_reg, PxScale::from(22.0), "Kernel:");
        let tx = lcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            p2_y + 8 + 2,
            PxScale::from(22.0),
            font_reg,
            "Kernel:",
        );
        draw_text_mut(
            &mut img,
            ACCENT,
            tx,
            p2_y + 8,
            PxScale::from(22.0),
            font_reg,
            "Kernel:",
        );
    }
    {
        let tw = text_width(font_bold, PxScale::from(28.0), &stats.kernel);
        let tx = lcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            p2_y + 44 + 2,
            PxScale::from(28.0),
            font_bold,
            &stats.kernel,
        );
        draw_text_mut(
            &mut img,
            WHITE,
            tx,
            p2_y + 44,
            PxScale::from(28.0),
            font_bold,
            &stats.kernel,
        );
    }

    // WM pill
    {
        let tw = text_width(font_reg, PxScale::from(22.0), "WM:");
        let tx = rcx_p - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            p2_y + 8 + 2,
            PxScale::from(22.0),
            font_reg,
            "WM:",
        );
        draw_text_mut(
            &mut img,
            ACCENT,
            tx,
            p2_y + 8,
            PxScale::from(22.0),
            font_reg,
            "WM:",
        );
    }
    {
        let tw = text_width(font_bold, PxScale::from(28.0), &stats.wm);
        let tx = rcx_p - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            p2_y + 44 + 2,
            PxScale::from(28.0),
            font_bold,
            &stats.wm,
        );
        draw_text_mut(
            &mut img,
            WHITE,
            tx,
            p2_y + 44,
            PxScale::from(28.0),
            font_bold,
            &stats.wm,
        );
    }

    // ══════════════════════════════════════════════════════════════
    //  BOLLA 4 — MEMORY
    // ══════════════════════════════════════════════════════════════
    let b4_y = b3_y + b3_h + gap_y;
    draw_bubble(&mut img, pad_x, b4_y, bw, b4_h, 28, BUBBLE);

    {
        let tw = text_width(font_light, PxScale::from(24.0), "Memory");
        let tx = bcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            b4_y + 14 + 2,
            PxScale::from(24.0),
            font_light,
            "Memory",
        );
        draw_text_mut(
            &mut img,
            GRAY,
            tx,
            b4_y + 14,
            PxScale::from(24.0),
            font_light,
            "Memory",
        );
    }

    let p3_y = b4_y + 48;
    draw_bubble(&mut img, pill_l_x, p3_y, pill_w, pill_h, 20, BUBBLE_INNER);
    draw_bubble(&mut img, pill_r_x, p3_y, pill_w, pill_h, 20, BUBBLE_INNER);

    // RAM pill
    {
        let tw = text_width(font_reg, PxScale::from(26.0), "RAM:");
        let tx = lcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            p3_y + 8 + 2,
            PxScale::from(26.0),
            font_reg,
            "RAM:",
        );
        draw_text_mut(
            &mut img,
            ACCENT,
            tx,
            p3_y + 8,
            PxScale::from(26.0),
            font_reg,
            "RAM:",
        );
    }
    {
        let tw = text_width(font_bold, PxScale::from(24.0), &stats.ram_gb);
        let tx = lcx - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            p3_y + 44 + 2,
            PxScale::from(24.0),
            font_bold,
            &stats.ram_gb,
        );
        draw_text_mut(
            &mut img,
            WHITE,
            tx,
            p3_y + 44,
            PxScale::from(24.0),
            font_bold,
            &stats.ram_gb,
        );
    }

    // Disk pill
    {
        let tw = text_width(font_reg, PxScale::from(26.0), "Disk:");
        let tx = rcx_p - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            p3_y + 8 + 2,
            PxScale::from(26.0),
            font_reg,
            "Disk:",
        );
        draw_text_mut(
            &mut img,
            ACCENT,
            tx,
            p3_y + 8,
            PxScale::from(26.0),
            font_reg,
            "Disk:",
        );
    }
    {
        let tw = text_width(font_bold, PxScale::from(24.0), &stats.disk_gb);
        let tx = rcx_p - (tw / 2.0) as i32;
        draw_text_mut(
            &mut img,
            sh,
            tx + 1,
            p3_y + 44 + 2,
            PxScale::from(24.0),
            font_bold,
            &stats.disk_gb,
        );
        draw_text_mut(
            &mut img,
            WHITE,
            tx,
            p3_y + 44,
            PxScale::from(24.0),
            font_bold,
            &stats.disk_gb,
        );
    }

    // ── encode JPEG ───────────────────────────────────────────────
    let rgb: Vec<u8> = img.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut buf = Vec::new();
    Encoder::new(&mut buf, 88)
        .encode(&rgb, W as u16, H as u16, ColorType::Rgb)
        .expect("encode JPEG fallito");
    buf
}

// ── main ──────────────────────────────────────────────────────────────────────

fn main() -> rusb::Result<()> {
    let font_bold = FontRef::try_from_slice(FONT_BOLD).expect("font bold");
    let font_reg = FontRef::try_from_slice(FONT_REG).expect("font regular");
    let font_light = FontRef::try_from_slice(FONT_LIGHT).expect("font light");

    let wallpaper = image::load_from_memory(WALLPAPER)
        .expect("wallpaper embedded non valido")
        .resize_to_fill(W, H, image::imageops::FilterType::Lanczos3)
        .to_rgba8();

    println!("Wallpaper caricato  {}x{}", W, H);

    let mut sys = System::new();
    let mut components = Components::new_with_refreshed_list();
    sys.refresh_cpu_usage();
    std::thread::sleep(Duration::from_millis(200));

    let ctx = Context::new()?;
    let handle = open_device(&ctx)?;

    println!("Loop avviato -- Ctrl+C per uscire");

    loop {
        let t0 = std::time::Instant::now();
        let stats = read_stats(&mut sys, &mut components);
        let jpeg = render_frame(&wallpaper, &stats, &font_bold, &font_reg, &font_light);

        if let Err(e) = send_frame(&handle, &jpeg) {
            eprintln!("Errore invio frame: {e}");
        }

        let elapsed = t0.elapsed();
        if elapsed < Duration::from_secs(1) {
            std::thread::sleep(Duration::from_secs(1) - elapsed);
        }
    }
}
