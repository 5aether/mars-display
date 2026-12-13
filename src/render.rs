use crate::config::{AppConfig, ModuleKind};
use crate::constants::*;
use crate::stats::Stats;
use crate::video::load_video_frame;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{imageops, Rgba, RgbaImage};
use imageproc::drawing::draw_text_mut;
use jpeg_encoder::{ColorType, Encoder};

pub fn text_width(font: &FontRef, scale: PxScale, text: &str) -> f32 {
    let sf = font.as_scaled(scale);
    let mut w = 0.0f32;
    for c in text.chars() {
        w += sf.h_advance(font.glyph_id(c));
    }
    w
}

pub fn blend(base: u8, over: u8, alpha: u8) -> u8 {
    let a = alpha as u32;
    ((base as u32 * (255 - a) + over as u32 * a) / 255) as u8
}

pub fn in_rounded_rect(dx: i32, dy: i32, bw: i32, bh: i32, r: i32) -> bool {
    if dx < 0 || dy < 0 || dx >= bw || dy >= bh {
        return false;
    }
    if dx >= r && dx < bw - r {
        return true;
    }
    if dy >= r && dy < bh - r {
        return true;
    }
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

pub fn draw_bubble(img: &mut RgbaImage, bx: i32, by: i32, bw: i32, bh: i32, r: i32, fill: Rgba<u8>) {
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
            if in_rounded_rect(dx, dy, bw, bh, r) {
                let p = img.get_pixel_mut(px_x as u32, px_y as u32);
                p[0] = blend(p[0], fr, alpha);
                p[1] = blend(p[1], fg, alpha);
                p[2] = blend(p[2], fb, alpha);
            }
        }
    }
}

pub fn apply_gradient(img: &mut RgbaImage, start_y: u32, end_y: u32, alpha_top: u8, alpha_bot: u8) {
    let range = (end_y - start_y) as f32;
    if range <= 0.0 {
        return;
    }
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

pub fn apply_blur_region(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, sigma: f32) {
    if sigma <= 0.0 {
        return;
    }
    let pad = (sigma * 3.0).ceil() as i32;
    let x0 = (x - pad).max(0);
    let y0 = (y - pad).max(0);
    let x1 = (x + w + pad).min(W as i32);
    let y1 = (y + h + pad).min(H as i32);
    let rw = (x1 - x0) as u32;
    let rh = (y1 - y0) as u32;
    if rw == 0 || rh == 0 {
        return;
    }
    let mut region = RgbaImage::new(rw, rh);
    for dy in 0..rh {
        for dx in 0..rw {
            let px = img.get_pixel((x0 as u32) + dx, (y0 as u32) + dy);
            region.put_pixel(dx, dy, *px);
        }
    }
    let blurred = image::imageops::blur(&region, sigma);
    for dy in 0..rh {
        for dx in 0..rw {
            let px = blurred.get_pixel(dx, dy);
            img.put_pixel((x0 as u32) + dx, (y0 as u32) + dy, *px);
        }
    }
}

pub fn draw_rounded_border(img: &mut RgbaImage, bx: i32, by: i32, bw: i32, bh: i32, r: i32, width: f32, color: Rgba<u8>) {
    let w = width.ceil() as i32;
    if w <= 0 {
        return;
    }
    let alpha = color[3];
    let fr = color[0];
    let fg = color[1];
    let fb = color[2];
    let outer_r = r + w;
    for dy in -w..bh + w {
        for dx in -w..bw + w {
            let px_x = bx + dx;
            let px_y = by + dy;
            if px_x < 0 || px_y < 0 || px_x >= W as i32 || px_y >= H as i32 {
                continue;
            }
            let in_outer = in_rounded_rect(dx + w, dy + w, bw + w * 2, bh + w * 2, outer_r);
            let in_inner = in_rounded_rect(dx, dy, bw, bh, r);
            if !in_outer || in_inner {
                continue;
            }
            let p = img.get_pixel_mut(px_x as u32, px_y as u32);
            p[0] = blend(p[0], fr, alpha);
            p[1] = blend(p[1], fg, alpha);
            p[2] = blend(p[2], fb, alpha);
        }
    }
}

pub fn font_for<'a>(name: &str, bold: &'a FontRef<'a>, reg: &'a FontRef<'a>, light: &'a FontRef<'a>) -> &'a FontRef<'a> {
    match name {
        "regular" => reg,
        "light" => light,
        _ => bold,
    }
}

pub fn draw_weather_icon(img: &mut RgbaImage, cx: i32, cy: i32, size: i32, code: i64, color: Rgba<u8>) {
    use imageproc::drawing::{draw_filled_circle_mut, draw_line_segment_mut};
    let s = size as f32;
    let cloud = Rgba([200u8, 200, 220, 255]);
    let draw_cloud = |img: &mut RgbaImage, cx: i32, cy: i32, r: i32| {
        draw_filled_circle_mut(img, (cx, cy), r, cloud);
        draw_filled_circle_mut(img, (cx - r, cy + r / 2), r, cloud);
        draw_filled_circle_mut(img, (cx + r, cy + r / 2), r, cloud);
        draw_filled_circle_mut(img, (cx, cy + r), (r * 3 / 4).max(2), cloud);
    };
    match code {
        0 => {
            draw_filled_circle_mut(img, (cx, cy), (size / 3).max(3), color);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let x1 = cx + (s * 0.42 * a.cos()) as i32;
                let y1 = cy + (s * 0.42 * a.sin()) as i32;
                let x2 = cx + (s * 0.78 * a.cos()) as i32;
                let y2 = cy + (s * 0.78 * a.sin()) as i32;
                draw_line_segment_mut(img, (x1 as f32, y1 as f32), (x2 as f32, y2 as f32), color);
            }
        }
        1 | 2 | 3 => {
            draw_filled_circle_mut(img, (cx - size / 4, cy - size / 4), (size / 4).max(2), color);
            draw_cloud(img, cx + size / 6, cy + size / 6, (size / 4).max(3));
        }
        45 | 48 => {
            for i in 0..3 {
                let yy = cy - size / 3 + i * (size / 3);
                draw_line_segment_mut(img, ((cx - size / 2) as f32, yy as f32), ((cx + size / 2) as f32, yy as f32), color);
            }
        }
        51..=57 | 61..=67 | 80..=82 => {
            draw_cloud(img, cx, cy - size / 4, (size / 4).max(3));
            for i in 0..3 {
                let xx = cx - size / 3 + i * (size / 3);
                draw_line_segment_mut(img, (xx as f32, (cy + size / 6) as f32), ((xx - 2) as f32, (cy + size / 2) as f32), color);
            }
        }
        71..=77 | 85 | 86 => {
            draw_cloud(img, cx, cy - size / 4, (size / 4).max(3));
            for i in 0..3 {
                let xx = cx - size / 3 + i * (size / 3);
                let yy = cy + size / 4 + (i % 2) * 4;
                imageproc::drawing::draw_filled_circle_mut(img, (xx, yy), 2, color);
            }
        }
        95 | 96 | 99 => {
            draw_cloud(img, cx, cy - size / 4, (size / 4).max(3));
            let pts = [(cx, cy), (cx - 3, cy + size / 2), (cx + 2, cy + size / 3), (cx - 1, cy + size)];
            for w in pts.windows(2) {
                draw_line_segment_mut(img, (w[0].0 as f32, w[0].1 as f32), (w[1].0 as f32, w[1].1 as f32), color);
            }
        }
        _ => {
            draw_cloud(img, cx, cy, (size / 4).max(3));
        }
    }
}

pub fn draw_progress_bar(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, r: i32, pct: f32, track: Rgba<u8>, fill: Rgba<u8>) {
    draw_bubble(img, x, y, w, h, r, track);
    let fw = ((w as f32) * (pct.clamp(0.0, 100.0) / 100.0)) as i32;
    if fw > 0 {
        draw_bubble(img, x, y, fw, h, r, fill);
    }
}

pub fn draw_graph(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, r: i32, values: &[f32], fill: Rgba<u8>, track: Rgba<u8>) {
    draw_bubble(img, x, y, w, h, r, track);
    if values.is_empty() { return; }
    let n = values.len() as i32;
    let bar_w = (w / n).max(1);
    for (i, v) in values.iter().enumerate() {
        let bh = ((h as f32) * (v.clamp(0.0, 100.0) / 100.0)) as i32;
        let bx = x + i as i32 * bar_w;
        let by = y + h - bh;
        if bh > 0 {
            draw_bubble(img, bx, by, bar_w.saturating_sub(1).max(1), bh, 2, fill);
        }
    }
}

static IMAGE_SOURCE_CACHE: std::sync::Mutex<Option<std::collections::HashMap<String, RgbaImage>>> =
    std::sync::Mutex::new(None);

pub fn load_image_source(path: &str, w: i32, h: i32) -> Option<RgbaImage> {
    let mtime = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
    let key = format!("{}|{}x{}|{:?}", path, w, h, mtime);
    {
        let guard = IMAGE_SOURCE_CACHE.lock().unwrap();
        if let Some(map) = guard.as_ref() {
            if let Some(img) = map.get(&key) {
                return Some(img.clone());
            }
        }
    }
    let img = image::open(path).ok()?;
    let out = img.resize_to_fill(w as u32, h as u32, imageops::FilterType::Triangle).to_rgba8();
    let mut guard = IMAGE_SOURCE_CACHE.lock().unwrap();
    let map = guard.get_or_insert_with(std::collections::HashMap::new);
    map.insert(key, out.clone());
    Some(out)
}

pub fn draw_rounded_image(img: &mut RgbaImage, bx: i32, by: i32, bw: i32, bh: i32, r: i32, src: &RgbaImage, gradient: bool, gt: u8, gb: u8) {
    for dy in 0..bh {
        for dx in 0..bw {
            if !in_rounded_rect(dx, dy, bw, bh, r) {
                continue;
            }
            let px_x = bx + dx;
            let px_y = by + dy;
            if px_x < 0 || px_y < 0 || px_x >= W as i32 || px_y >= H as i32 {
                continue;
            }
            let sx = dx * src.width() as i32 / bw.max(1);
            let sy = dy * src.height() as i32 / bh.max(1);
            let sx = sx.clamp(0, src.width() as i32 - 1) as u32;
            let sy = sy.clamp(0, src.height() as i32 - 1) as u32;
            let mut p = *src.get_pixel(sx, sy);
            if gradient {
                let t = dy as f32 / bh.max(1) as f32;
                let a = (gt as f32 + t * (gb as f32 - gt as f32)) as u8;
                let inv = 255u8.saturating_sub(a);
                p[0] = (p[0] as u32 * inv as u32 / 255) as u8;
                p[1] = (p[1] as u32 * inv as u32 / 255) as u8;
                p[2] = (p[2] as u32 * inv as u32 / 255) as u8;
            }
            img.put_pixel(px_x as u32, px_y as u32, p);
        }
    }
}

static WALLPAPER_CACHE: std::sync::Mutex<Option<(String, Option<std::time::SystemTime>, RgbaImage)>> =
    std::sync::Mutex::new(None);

pub fn load_wallpaper(cfg: &AppConfig, now: f64) -> RgbaImage {
    if let Some(path) = &cfg.background {
        let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
        let is_video = matches!(ext.as_str(), "mp4" | "mkv" | "webm" | "mov" | "avi");
        if is_video {
            if let Some(img) = load_video_frame(path, now, W as i32, H as i32) {
                return img;
            }
        } else {
            let mtime = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
            {
                let guard = WALLPAPER_CACHE.lock().unwrap();
                if let Some((cp, ct, img)) = guard.as_ref() {
                    if cp == path && *ct == mtime {
                        return img.clone();
                    }
                }
            }
            if let Ok(img) = image::open(path) {
                let out = img.resize_to_fill(W, H, imageops::FilterType::Lanczos3).to_rgba8();
                let mut guard = WALLPAPER_CACHE.lock().unwrap();
                *guard = Some((path.clone(), mtime, out.clone()));
                return out;
            }
        }
    }
    RgbaImage::from_pixel(W, H, Rgba([20, 20, 30, 255]))
}

pub fn render_frame(
    wallpaper: &RgbaImage,
    stats: &Stats,
    font_bold: &FontRef,
    font_reg: &FontRef,
    font_light: &FontRef,
    cfg: &AppConfig,
    now: f64,
) -> Vec<u8> {
    let mut img = wallpaper.clone();
    if cfg.gradient {
        apply_gradient(&mut img, 0, H, cfg.gradient_alpha_top, cfg.gradient_alpha_bot);
    }

    let sh = Rgba([0u8, 0, 0, 160]);

    let order: Vec<usize> = cfg.modules.iter().enumerate().filter(|(_, m)| matches!(m.kind, ModuleKind::Container)).map(|(i, _)| i).chain(cfg.modules.iter().enumerate().filter(|(_, m)| !matches!(m.kind, ModuleKind::Container)).map(|(i, _)| i)).collect();
    for i in order {
        let m = &cfg.modules[i];
        if m.blur > 0.0 {
            apply_blur_region(&mut img, m.x, m.y, m.w, m.h, m.blur);
        }
        let fill = Rgba(m.fill);
        let color = Rgba(m.color);

        let font = font_for(&m.font, font_bold, font_reg, font_light);
        let bcx = m.x + m.w / 2;

        match m.kind {
            ModuleKind::Container => {
                draw_bubble(&mut img, m.x, m.y, m.w, m.h, m.radius, fill);
                if m.border_width > 0.0 {
                    let bc = Rgba(m.border_color);
                    draw_rounded_border(&mut img, m.x, m.y, m.w, m.h, m.radius, m.border_width, bc);
                }
            }
            ModuleKind::Label => {
                let text = m.label.clone();
                {
                    let scale = PxScale::from(m.font_size);
                    let tw = text_width(font, scale, &text);
                    let tx = bcx - (tw / 2.0) as i32;
                    let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                    draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                    draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                }
                continue;
            }
            ModuleKind::CpuUsage => {
                let text = format!("{:.0}%", stats.cpu_pct);
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::CpuTemp => {
                let text = stats.cpu_temp.map(|t| format!("{:.0}°C", t)).unwrap_or_else(|| "—".into());
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::GpuUsage => {
                let text = stats.gpu_pct.map(|p| format!("{:.0}%", p)).unwrap_or_else(|| "—".into());
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::GpuTemp => {
                let text = stats.gpu_temp.map(|t| format!("{:.0}°C", t)).unwrap_or_else(|| "—".into());
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::CpuName => {
                let text = if stats.cpu_name.is_empty() { "CPU".into() } else { stats.cpu_name.clone() };
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::RamUsage => {
                let text = format!("{:.0}%", stats.ram_pct);
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::RamSpace => {
                let text = format!("{} / {}", stats.ram_used_gb, stats.ram_free_gb);
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::GpuName => {
                let text = if stats.gpu_name.is_empty() { "GPU".into() } else { stats.gpu_name.clone() };
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::DiskSpace => {
                let text = format!("{} / {}", stats.disk_used_gb, stats.disk_free_gb);
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::Clock => {
                let text = stats.time_str.clone();
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::Date => {
                let text = stats.date_str.clone();
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::MediaPlayer => {
                let mut cy = m.y + 4;
                if m.media_show_cover {
                    if let Some(bytes) = &stats.media.cover {
                        if let Ok(dynimg) = image::load_from_memory(bytes) {
                            let img2 = dynimg.resize_to_fill((m.w.min(m.h)) as u32, (m.w.min(m.h)) as u32, imageops::FilterType::Triangle).to_rgba8();
                            let side = img2.width().min(img2.height()) as i32;
                            let cx = m.x + (m.w - side) / 2;
                            for dy in 0..side {
                                for dx in 0..side {
                                    let px = img2.get_pixel(dx as u32, dy as u32);
                                    let ix = cx + dx as i32;
                                    let iy = cy + dy as i32;
                                    if ix >= 0 && iy >= 0 && ix < W as i32 && iy < H as i32 {
                                        img.put_pixel(ix as u32, iy as u32, *px);
                                    }
                                }
                            }
                            cy += side + 6;
                        }
                    }
                }
                let title = if stats.media.title.is_empty() { "—".into() } else { stats.media.title.clone() };
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &title);
                let tx = m.x + (m.w / 2) - (tw / 2.0) as i32;
                draw_text_mut(&mut img, sh, tx + 1, cy + 2, scale, font, &title);
                draw_text_mut(&mut img, color, tx, cy, scale, font, &title);
                cy += m.font_size as i32 + 4;
                let artist = stats.media.artist.clone();
                let ascale = PxScale::from((m.font_size * 0.7).max(10.0));
                let twa = text_width(font, ascale, &artist);
                let txa = m.x + (m.w / 2) - (twa / 2.0) as i32;
                let gray = Rgba([180u8, 180, 200, 255]);
                draw_text_mut(&mut img, sh, txa + 1, cy + 2, ascale, font, &artist);
                draw_text_mut(&mut img, gray, txa, cy, ascale, font, &artist);
                cy += (m.font_size * 0.7) as i32 + 8;
                if m.media_show_seekbar && stats.media.duration_ms > 0 {
                    let pct = (stats.media.position_ms as f32 / stats.media.duration_ms as f32 * 100.0).clamp(0.0, 100.0);
                    let barh = 6;
                    let track = Rgba([60u8, 60, 70, 200]);
                    let fill = Rgba(m.color);
                    draw_progress_bar(&mut img, m.x + 4, cy, m.w - 8, barh, 3, pct, track, fill);
                }
                continue;
            }
            ModuleKind::DiskUsage => {
                let text = format!("{:.0}%", stats.disk_pct);
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::Weather => {
                let isz = (m.font_size as i32 * 2).max(18);
                let icx = m.x + isz / 2 + 4;
                let icy = m.y + m.h / 2;
                draw_weather_icon(&mut img, icx, icy, isz, stats.weather_code, color);
                let text = if let Some(t) = stats.weather_temp {
                    format!("{:.0}°C", t)
                } else {
                    crate::stats::weather_code_desc(stats.weather_code)
                };
                let scale = PxScale::from(m.font_size);
                let tx = icx + isz / 2 + 8;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                if m.weather_show_forecast {
                    let days = m.weather_forecast_days.clamp(1, 7) as usize;
                    let small = PxScale::from((m.font_size * 0.5).max(9.0));
                    let mut cy = ty + m.font_size as i32 + 6;
                    for fc in stats.weather_forecast.iter().take(days) {
                        let t = format!("{}  {:.0}/{:.0}°C", crate::stats::weather_code_desc(fc.code), fc.temp_max, fc.temp_min);
                        let twf = text_width(font, small, &t);
                        let txf = m.x + (m.w / 2) - (twf / 2.0) as i32;
                        draw_text_mut(&mut img, sh, txf + 1, cy + 2, small, font, &t);
                        draw_text_mut(&mut img, color, txf, cy, small, font, &t);
                        cy += (m.font_size * 0.5) as i32 + 4;
                    }
                }
                continue;
            }
            ModuleKind::WeatherIcon => {
                let isz = (m.font_size as i32 * 2).max(18);
                let icx = bcx;
                let icy = m.y + m.h / 2;
                draw_weather_icon(&mut img, icx, icy, isz, stats.weather_code, color);
                continue;
            }
            ModuleKind::WeatherTemp => {
                let text = stats.weather_temp.map(|t| format!("{:.0}°C", t)).unwrap_or_else(|| "—".into());
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::WeatherDesc => {
                let text = crate::stats::weather_code_desc(stats.weather_code);
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::WeatherForecast => {
                let days = m.weather_forecast_days.clamp(1, 7) as usize;
                let small = PxScale::from(m.font_size);
                let mut cy = m.y + 2;
                for fc in stats.weather_forecast.iter().take(days) {
                    let t = format!("{}  {:.0}/{:.0}°C", crate::stats::weather_code_desc(fc.code), fc.temp_max, fc.temp_min);
                    let twf = text_width(font, small, &t);
                    let txf = bcx - (twf / 2.0) as i32;
                    draw_text_mut(&mut img, sh, txf + 1, cy + 2, small, font, &t);
                    draw_text_mut(&mut img, color, txf, cy, small, font, &t);
                    cy += m.font_size as i32 + 4;
                }
                continue;
            }
            ModuleKind::MediaCover => {
                if let Some(bytes) = &stats.media.cover {
                    if let Ok(dynimg) = image::load_from_memory(bytes) {
                        let side = m.w.min(m.h);
                        let src = dynimg.resize_to_fill(side as u32, side as u32, imageops::FilterType::Triangle).to_rgba8();
                        let cx = m.x + (m.w - side) / 2;
                        let cy = m.y + (m.h - side) / 2;
                        draw_rounded_image(&mut img, cx, cy, side, side, m.radius, &src, m.gradient, m.gradient_top, m.gradient_bot);
                    }
                }
                continue;
            }
            ModuleKind::MediaTitle => {
                let text = if stats.media.title.is_empty() { "—".into() } else { stats.media.title.clone() };
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::MediaArtist => {
                let text = stats.media.artist.clone();
                let scale = PxScale::from(m.font_size);
                let tw = text_width(font, scale, &text);
                let tx = bcx - (tw / 2.0) as i32;
                let ty = m.y + (m.h / 2 - (m.font_size as i32 / 2));
                draw_text_mut(&mut img, sh, tx + 1, ty + 2, scale, font, &text);
                draw_text_mut(&mut img, color, tx, ty, scale, font, &text);
                continue;
            }
            ModuleKind::MediaSeekbar => {
                if stats.media.duration_ms > 0 {
                    let pct = (stats.media.position_ms as f32 / stats.media.duration_ms as f32 * 100.0).clamp(0.0, 100.0);
                    let barh = m.seekbar_thickness.clamp(1, m.h.max(1));
                    let track = Rgba([60u8, 60, 70, 200]);
                    let fill = Rgba(m.color);
                    draw_progress_bar(&mut img, m.x + 2, m.y + (m.h - barh) / 2, m.w - 4, barh, m.radius.min(4), pct, track, fill);
                }
                continue;
            }
            ModuleKind::Image => {
                if let Some(path) = &m.source {
                    if let Some(src) = load_image_source(path, m.w, m.h) {
                        draw_rounded_image(&mut img, m.x, m.y, m.w, m.h, m.radius, &src, m.gradient, m.gradient_top, m.gradient_bot);
                    }
                }
                if m.border_width > 0.0 {
                    let bc = Rgba(m.border_color);
                    draw_rounded_border(&mut img, m.x, m.y, m.w, m.h, m.radius, m.border_width, bc);
                }
                continue;
            }
            ModuleKind::Video => {
                if let Some(path) = &m.source {
                    if let Some(src) = load_video_frame(path, now, m.w, m.h) {
                        draw_rounded_image(&mut img, m.x, m.y, m.w, m.h, m.radius, &src, m.gradient, m.gradient_top, m.gradient_bot);
                    }
                }
                if m.border_width > 0.0 {
                    let bc = Rgba(m.border_color);
                    draw_rounded_border(&mut img, m.x, m.y, m.w, m.h, m.radius, m.border_width, bc);
                }
                continue;
            }
        }
    }

    let raw = img.as_raw();
    let mut rgb = Vec::with_capacity((W as usize) * (H as usize) * 3);
    for chunk in raw.chunks_exact(4) {
        rgb.push(chunk[0]);
        rgb.push(chunk[1]);
        rgb.push(chunk[2]);
    }
    let mut buf = Vec::new();
    Encoder::new(&mut buf, 40)
        .encode(&rgb, W as u16, H as u16, ColorType::Rgb)
        .expect("JPEG encode failed");
    buf
}
