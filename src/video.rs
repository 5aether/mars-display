use std::io::Read;
use std::process::{Command, Stdio};

struct VideoStream {
    latest: std::sync::Mutex<Option<image::RgbaImage>>,
    _child: std::sync::Mutex<Option<std::process::Child>>,
}

impl Drop for VideoStream {
    fn drop(&mut self) {
        if let Ok(mut c) = self._child.lock() {
            if let Some(child) = c.as_mut() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

static VIDEO_STREAMS: std::sync::Mutex<Option<std::collections::HashMap<String, Option<std::sync::Arc<VideoStream>>>>> =
    std::sync::Mutex::new(None);

static VIDEO_DURATIONS: std::sync::Mutex<Option<std::collections::HashMap<String, f64>>> =
    std::sync::Mutex::new(None);

fn video_duration(path: &str) -> Option<f64> {
    {
        let guard = VIDEO_DURATIONS.lock().unwrap();
        if let Some(map) = guard.as_ref() {
            if let Some(&d) = map.get(path) {
                return if d > 0.0 { Some(d) } else { None };
            }
        }
    }
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=duration", "-of", "csv=p=0", path])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    let d = s.split(',').find_map(|p| p.trim().parse::<f64>().ok()).unwrap_or(0.0);
    let mut guard = VIDEO_DURATIONS.lock().unwrap();
    let map = guard.get_or_insert_with(std::collections::HashMap::new);
    map.insert(path.to_string(), d);
    if d > 0.0 { Some(d) } else { None }
}

fn spawn_video_stream(path: &str, w: i32, h: i32) -> Option<std::sync::Arc<VideoStream>> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut child = Command::new("ffmpeg")
        .args([
            "-re",
            "-stream_loop",
            "-1",
            "-i",
            path,
            "-vf",
            &format!("fps=10,scale={}:{}:flags=fast_bilinear,format=rgba", w, h),
            "-f",
            "rawvideo",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let stream = std::sync::Arc::new(VideoStream {
        latest: std::sync::Mutex::new(None),
        _child: std::sync::Mutex::new(Some(child)),
    });
    let stream_clone = stream.clone();
    let frame_bytes = (w as usize) * (h as usize) * 4;
    std::thread::spawn(move || {
        let mut reader = stdout;
        let mut buf = vec![0u8; frame_bytes];
        loop {
            if reader.read_exact(&mut buf).is_err() {
                break;
            }
            if let Some(img) = image::RgbaImage::from_raw(w as u32, h as u32, buf.clone()) {
                if let Ok(mut latest) = stream_clone.latest.lock() {
                    *latest = Some(img);
                }
            }
        }
    });
    Some(stream)
}

fn get_video_stream(path: &str, w: i32, h: i32) -> Option<std::sync::Arc<VideoStream>> {
    let key = format!("{}|{}x{}", path, w, h);
    let mut reg = VIDEO_STREAMS.lock().unwrap();
    let map = reg.get_or_insert_with(std::collections::HashMap::new);
    if let Some(existing) = map.get(&key) {
        return existing.clone();
    }
    let created = spawn_video_stream(path, w, h);
    map.insert(key, created.clone());
    created
}

fn extract_video_frame(path: &str, t: f64, w: i32, h: i32) -> Option<image::RgbaImage> {
    let t = if let Some(d) = video_duration(path) {
        if d > 0.0 { t.rem_euclid(d) } else { t }
    } else {
        t
    };
    let vf = format!("scale={}:{}:flags=fast_bilinear", w, h);
    let out = Command::new("ffmpeg")
        .args([
            "-y",
            "-ss",
            &format!("{:.2}", t),
            "-i",
            path,
            "-frames:v",
            "1",
            "-vf",
            &vf,
            "-q:v",
            "5",
            "-f",
            "image2pipe",
            "-vcodec",
            "mjpeg",
            "-",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let img = image::load_from_memory(&out.stdout).ok()?;
    Some(img.to_rgba8())
}

pub fn load_video_frame(path: &str, t: f64, w: i32, h: i32) -> Option<image::RgbaImage> {
    if let Some(stream) = get_video_stream(path, w, h) {
        if let Ok(guard) = stream.latest.lock() {
            if let Some(frame) = guard.as_ref() {
                return Some(frame.clone());
            }
        }
        return None;
    }
    extract_video_frame(path, t, w, h)
}
