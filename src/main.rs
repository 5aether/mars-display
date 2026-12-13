use mars::*;
use std::time::{Duration, SystemTime};

fn file_mtime(p: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(p).ok().and_then(|m| m.modified().ok())
}

fn main() -> rusb::Result<()> {
    let mut cfg = load_config();
    let (mut font_bold, mut font_reg, mut font_light) = load_fonts(&cfg);
    let start = SystemTime::now();
    let mut cfg_mtime = file_mtime(&config_path());

    let mut sys = System::new();
    let mut components = Components::new_with_refreshed_list();
    sys.refresh_cpu_usage();
    std::thread::sleep(Duration::from_millis(200));

    let ctx = rusb::Context::new()?;
    let handle = open_device(&ctx)?;

    println!("Loop started -- Ctrl+C to exit");

    loop {
        let t0 = std::time::Instant::now();

        // hot reload config
        let new_mtime = file_mtime(&config_path());
        if new_mtime != cfg_mtime {
            cfg = load_config();
            let (b, r, l) = load_fonts(&cfg);
            font_bold = b;
            font_reg = r;
            font_light = l;
            cfg_mtime = new_mtime;
            println!("Config reloaded");
        }

        let now = start.elapsed().unwrap_or_default().as_secs_f64();
        let wallpaper = load_wallpaper(&cfg, now);
        let stats = read_stats(&mut sys, &mut components, "");
        let jpeg = render_frame(&wallpaper, &stats, &font_bold, &font_reg, &font_light, &cfg, now);

        if let Err(e) = send_frame(&handle, &jpeg) {
            eprintln!("Frame send error: {e}");
        }

        let elapsed = t0.elapsed();
        let target = Duration::from_millis(100); // ~10 FPS
        if elapsed < target {
            std::thread::sleep(target - elapsed);
        }
    }
}
