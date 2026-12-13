mod app;

use app::EditorApp;
use eframe::egui;
use mars::*;

impl eframe::App for EditorApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_bg_pick();
        if self.wallpaper_path != self.cfg.background || self.wallpaper_tex.is_none() || self.wallpaper_dirty {
            let mut img = load_wallpaper(&self.cfg, 0.0);
            if self.cfg.gradient {
                apply_gradient(&mut img, 0, H, self.cfg.gradient_alpha_top, self.cfg.gradient_alpha_bot);
            }
            let size = [img.width() as usize, img.height() as usize];
            let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
            self.wallpaper_tex = Some(ctx.load_texture("wallpaper", color, egui::TextureOptions::default()));
            self.wallpaper_path = self.cfg.background.clone();
            self.wallpaper_dirty = false;
        }
        let a = ctx.animate_bool(egui::Id::unique("show_add_anim"), self.show_add);
        if self.show_add || a > 0.001 && a < 0.999 {
            ctx.request_repaint();
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f32(1.0 / 60.0));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !ui.ctx().input(|i| i.pointer.any_down()) {
            self.drag = None;
            self.resize = None;
        }

        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                let plus = ui.add(egui::Button::new(egui::RichText::new("+").size(20.0).strong()));
                if plus.clicked() {
                    self.show_add = !self.show_add;
                }
                if plus.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if let Some(i) = self.selected {
                    if ui.button("Remove").clicked() {
                        if i < self.cfg.modules.len() {
                            self.cfg.modules.remove(i);
                            self.selected = None;
                            self.status = "Module removed".into();
                        }
                    }
                }
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new("Apply").fill(egui::Color32::from_rgb(80, 160, 220))).clicked() {
                        match save_config(&self.cfg) {
                            Ok(_) => self.status = "Applied".into(),
                            Err(e) => self.status = format!("Error: {e}"),
                        }
                    }
                });
            });
        });

        let add_anim = ui.ctx().animate_bool(egui::Id::unique("show_add_anim"), self.show_add);
        if add_anim > 0.001 {
            let anim = add_anim;
            egui::Area::new(egui::Id::unique("add_popup"))
                .fixed_pos(egui::pos2(12.0, 46.0))
                .order(egui::Order::Foreground)
                .interactable(self.show_add)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style())
                        .corner_radius(egui::CornerRadius::same(12))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 4],
                            blur: 12,
                            spread: 0,
                            color: egui::Color32::from_black_alpha(80),
                        })
                        .fill(egui::Color32::from_rgba_unmultiplied(28, 28, 34, (230.0 * anim) as u8))
                        .show(ui, |ui| {
                            ui.set_opacity(anim);
                            ui.set_min_width(180.0);
                            egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                            let sections: &[(&str, &[(&str, ModuleKind)])] = &[
                                ("CPU", &[("Name", ModuleKind::CpuName), ("Usage", ModuleKind::CpuUsage), ("Temp", ModuleKind::CpuTemp)]),
                                ("GPU", &[("Name", ModuleKind::GpuName), ("Usage", ModuleKind::GpuUsage), ("Temp", ModuleKind::GpuTemp)]),
                                ("RAM", &[("Usage", ModuleKind::RamUsage), ("Space", ModuleKind::RamSpace)]),
                                ("DISK", &[("Usage", ModuleKind::DiskUsage), ("Space", ModuleKind::DiskSpace)]),
                                ("WEATHER", &[("Icon", ModuleKind::WeatherIcon), ("Temp", ModuleKind::WeatherTemp), ("Desc", ModuleKind::WeatherDesc), ("Forecast", ModuleKind::WeatherForecast)]),
                                ("MEDIA", &[("Cover", ModuleKind::MediaCover), ("Title", ModuleKind::MediaTitle), ("Artist", ModuleKind::MediaArtist), ("Seekbar", ModuleKind::MediaSeekbar)]),
                            ];
                            for (sec, items) in sections {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(*sec).strong().size(11.0));
                                    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.0), egui::Sense::hover());
                                    ui.painter().hline(rect.x_range(), rect.center().y, egui::Stroke::new(1.0, egui::Color32::from_gray(90)));
                                });
                                for (label, kind) in *items {
                                    let btn = ui.add(egui::Button::new(*label).frame(false).sense(egui::Sense::click()));
                                    if btn.clicked() {
                                        self.add_module(*kind);
                                        self.show_add = false;
                                    }
                                    if btn.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                }
                            }
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("OTHER").strong().size(11.0));
                                let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.0), egui::Sense::hover());
                                ui.painter().hline(rect.x_range(), rect.center().y, egui::Stroke::new(1.0, egui::Color32::from_gray(90)));
                            });
                            for (label, kind) in [
                                ("Container", ModuleKind::Container),
                                ("Label", ModuleKind::Label),
                                ("Clock", ModuleKind::Clock),
                                ("Image", ModuleKind::Image),
                                ("Video", ModuleKind::Video),
                                ("Date", ModuleKind::Date),
                            ] {
                                let btn = ui.add(egui::Button::new(label).frame(false).sense(egui::Sense::click()));
                                if btn.clicked() {
                                    self.add_module(kind);
                                    self.show_add = false;
                                }
                                if btn.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                            }
                            });
                        });
                });
        }

        egui::Panel::right("settings").resizable(false).default_size(420.0).min_size(420.0).max_size(420.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Settings");
            if let Some(i) = self.selected {
                if i < self.cfg.modules.len() {
                    let m = &mut self.cfg.modules[i];
                    if matches!(m.kind, ModuleKind::Container) {
                        ui.label(egui::RichText::new("Container").strong()); ui.add_space(4.0);
                        ui.horizontal(|ui| { ui.label("Fill color"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { let mut c = egui::Color32::from_rgba_unmultiplied(m.fill[0], m.fill[1], m.fill[2], m.fill[3]); if ui.color_edit_button_srgba(&mut c).changed() { m.fill = [c.r(), c.g(), c.b(), c.a()]; } }); });
                        ui.horizontal(|ui| { ui.label("Border color"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { let mut bc = egui::Color32::from_rgba_unmultiplied(m.border_color[0], m.border_color[1], m.border_color[2], m.border_color[3]); if ui.color_edit_button_srgba(&mut bc).changed() { m.border_color = [bc.r(), bc.g(), bc.b(), bc.a()]; } }); });
                        ui.horizontal(|ui| { ui.label("Radius"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.radius, 0..=60)); }); });
                        ui.horizontal(|ui| { ui.label("Border width"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.border_width, 0.0..=10.0)); }); });
                        ui.horizontal(|ui| { ui.label("Blur"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.blur, 0.0..=20.0)); }); });
                    } else if matches!(m.kind, ModuleKind::Label) {
                        ui.label(egui::RichText::new("Label").strong()); ui.add_space(4.0);
                        ui.horizontal(|ui| { ui.label("Label"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.text_edit_singleline(&mut m.label).changed() { let tw = (m.label.chars().count() as f32 * m.font_size * 0.55 + 20.0) as i32; m.w = tw.max(40); m.h = (m.font_size + 16.0) as i32; } }); });
                        ui.horizontal(|ui| { ui.label("Font"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { egui::ComboBox::from_label("").selected_text(&m.font).show_ui(ui, |ui| { for f in ["bold", "regular", "light"] { ui.selectable_value(&mut m.font, f.into(), f); } }); }); });
                        ui.horizontal(|ui| { ui.label("Font size"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.add(egui::Slider::new(&mut m.font_size, 8.0..=96.0)).changed() { let tw = (m.label.chars().count() as f32 * m.font_size * 0.55 + 20.0) as i32; m.w = tw.max(40); m.h = (m.font_size + 16.0) as i32; } }); });
                        ui.horizontal(|ui| { ui.label("Text color"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { let mut c = egui::Color32::from_rgba_unmultiplied(m.color[0], m.color[1], m.color[2], m.color[3]); if ui.color_edit_button_srgba(&mut c).changed() { m.color = [c.r(), c.g(), c.b(), c.a()]; } }); });
                    } else if matches!(m.kind, ModuleKind::Image | ModuleKind::Video) {
                        ui.label(egui::RichText::new(if matches!(m.kind, ModuleKind::Image) { "Image" } else { "Video" }).strong()); ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let mut src = m.source.clone().unwrap_or_default();
                            if ui.text_edit_singleline(&mut src).changed() {
                                m.source = if src.is_empty() { None } else { Some(src) };
                            }
                            if ui.button("Browse…").clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                                    .add_filter("Videos", &["mp4", "mkv", "webm", "mov", "avi"])
                                    .add_filter("All", &["png", "jpg", "jpeg", "webp", "mp4", "mkv", "webm", "mov", "avi"])
                                    .pick_file() {
                                    m.source = Some(path.display().to_string());
                                }
                            }
                        });
                        ui.horizontal(|ui| { ui.label("Radius"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.radius, 0..=60)); }); });
                        ui.horizontal(|ui| { ui.label("Blur"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.blur, 0.0..=20.0)); }); });
                        ui.horizontal(|ui| { ui.label("Border width"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.border_width, 0.0..=10.0)); }); });
                        if ui.checkbox(&mut m.gradient, "Gradient").changed() {}
                        ui.horizontal(|ui| { ui.label("Grad top"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.gradient_top, 0..=255)); }); });
                        ui.horizontal(|ui| { ui.label("Grad bottom"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.gradient_bot, 0..=255)); }); });
                    } else if matches!(m.kind, ModuleKind::MediaCover) {
                        ui.label(egui::RichText::new("Media Cover").strong()); ui.add_space(4.0);
                        ui.horizontal(|ui| { ui.label("Radius"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.radius, 0..=60)); }); });
                        ui.horizontal(|ui| { ui.label("Blur"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.blur, 0.0..=20.0)); }); });
                        if ui.checkbox(&mut m.gradient, "Gradient").changed() {}
                        ui.horizontal(|ui| { ui.label("Grad top"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.gradient_top, 0..=255)); }); });
                        ui.horizontal(|ui| { ui.label("Grad bottom"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.gradient_bot, 0..=255)); }); });
                    } else if matches!(m.kind, ModuleKind::MediaSeekbar) {
                        ui.label(egui::RichText::new("Media Seekbar").strong()); ui.add_space(4.0);
                        ui.horizontal(|ui| { ui.label("Thickness"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.seekbar_thickness, 1..=20)); }); });
                        ui.horizontal(|ui| { ui.label("Color"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { let mut c = egui::Color32::from_rgba_unmultiplied(m.color[0], m.color[1], m.color[2], m.color[3]); if ui.color_edit_button_srgba(&mut c).changed() { m.color = [c.r(), c.g(), c.b(), c.a()]; } }); });
                    } else {
                        let title = if matches!(m.kind, ModuleKind::CpuName | ModuleKind::CpuUsage | ModuleKind::CpuTemp) { "CPU" }
                            else if matches!(m.kind, ModuleKind::GpuName | ModuleKind::GpuUsage | ModuleKind::GpuTemp) { "GPU" }
                            else if matches!(m.kind, ModuleKind::RamUsage | ModuleKind::RamSpace) { "RAM" }
                            else if matches!(m.kind, ModuleKind::DiskUsage | ModuleKind::DiskSpace) { "DISK" }
                            else if matches!(m.kind, ModuleKind::Weather | ModuleKind::WeatherIcon | ModuleKind::WeatherTemp | ModuleKind::WeatherDesc | ModuleKind::WeatherForecast) { "WEATHER" }
                            else if matches!(m.kind, ModuleKind::Clock) { "CLOCK" }
                            else if matches!(m.kind, ModuleKind::Image) { "IMAGE" }
                            else if matches!(m.kind, ModuleKind::Video) { "VIDEO" }
                            else { "MEDIA" };
                        ui.label(egui::RichText::new(title).strong()); ui.add_space(4.0);
                        if matches!(m.kind, ModuleKind::Weather | ModuleKind::WeatherForecast) {
                            if matches!(m.kind, ModuleKind::Weather) {
                                if ui.checkbox(&mut m.weather_show_forecast, "Show forecast").changed() {}
                            }
                            ui.horizontal(|ui| { ui.label("Forecast days"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::Slider::new(&mut m.weather_forecast_days, 1..=7)); }); });
                        }
                        if matches!(m.kind, ModuleKind::MediaPlayer) {
                            if ui.checkbox(&mut m.media_show_cover, "Show cover").changed() {}
                            if ui.checkbox(&mut m.media_show_seekbar, "Show seekbar").changed() {}
                        }
                        if !matches!(m.kind, ModuleKind::MediaPlayer | ModuleKind::Image | ModuleKind::Video | ModuleKind::MediaCover | ModuleKind::Container | ModuleKind::WeatherIcon) {
                            ui.horizontal(|ui| { ui.label("Font size"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.add(egui::Slider::new(&mut m.font_size, 8.0..=96.0)).changed() { } }); });
                        }
                        ui.horizontal(|ui| { ui.label("Text color"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { let mut c = egui::Color32::from_rgba_unmultiplied(m.color[0], m.color[1], m.color[2], m.color[3]); if ui.color_edit_button_srgba(&mut c).changed() { m.color = [c.r(), c.g(), c.b(), c.a()]; } }); });
                    }
                    if ui.button("Delete").clicked() {
                        self.cfg.modules.remove(i);
                        self.selected = None;
                    }
                }
            } else {
                ui.label("Select a module on the canvas");
            }
            if self.selected.is_none() {
                ui.separator();
                ui.label(egui::RichText::new("Background").strong());
            ui.horizontal(|ui| {
                let mut bg = self.cfg.background.clone().unwrap_or_default();
                if ui.text_edit_singleline(&mut bg).changed() {
                    self.cfg.background = if bg.is_empty() { None } else { Some(bg) };
                }
                if ui.add_enabled(!self.picking_bg, egui::Button::new("Browse…")).clicked() {
                    self.start_bg_pick();
                }
            });
            if self.picking_bg {
                ui.label("Waiting for file picker…");
            }
            if ui.checkbox(&mut self.cfg.gradient, "Gradient").changed() { self.wallpaper_dirty = true; }
            ui.horizontal(|ui| { ui.label("Gradient alpha top"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.add(egui::Slider::new(&mut self.cfg.gradient_alpha_top, 0..=255)).changed() { self.wallpaper_dirty = true; } }); });
            ui.horizontal(|ui| { ui.label("Gradient alpha bottom"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.add(egui::Slider::new(&mut self.cfg.gradient_alpha_bot, 0..=255)).changed() { self.wallpaper_dirty = true; } }); });
            ui.separator();
            ui.label(egui::RichText::new("Fonts").strong());
            for (label, field) in [("Regular", 0usize), ("Bold", 1usize), ("Light", 2usize)] {
                let current = match field {
                    0 => self.cfg.font_regular.clone().unwrap_or_default(),
                    1 => self.cfg.font_bold.clone().unwrap_or_default(),
                    _ => self.cfg.font_light.clone().unwrap_or_default(),
                };
                let display = std::path::Path::new(&current).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| current.clone());
                ui.label(label);
                egui::ComboBox::from_id_salt(format!("font_{}", label))
                    .selected_text(if display.is_empty() { "(none)".to_string() } else { display })
                    .show_ui(ui, |ui| {
                        for p in &self.font_list {
                            let name = std::path::Path::new(p).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| p.clone());
                            let selected = current == *p;
                            if ui.selectable_label(selected, &name).clicked() {
                                match field {
                                    0 => self.cfg.font_regular = Some(p.clone()),
                                    1 => self.cfg.font_bold = Some(p.clone()),
                                    _ => self.cfg.font_light = Some(p.clone()),
                                }
                            }
                        }
                    });
            }
            }
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            let available = ui.available_size();
            let scale = (available.x / W as f32).min(available.y / H as f32).min(1.0);
            let canvas_size = egui::vec2(W as f32 * scale, H as f32 * scale);
            let (rect, response) = ui.centered_and_justified(|ui| ui.allocate_exact_size(canvas_size, egui::Sense::click_and_drag())).inner;
            let painter = ui.painter_at(rect);
            if let Some(tex) = &self.wallpaper_tex {
                painter.image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
            } else {
                painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(20, 20, 30));
            }

            for i in self.z_order_indices().into_iter().rev() {
                let m = &self.cfg.modules[i];
                let mr = egui::Rect::from_min_size(
                    rect.min + egui::vec2(m.x as f32 * scale, m.y as f32 * scale),
                    egui::vec2(m.w as f32 * scale, m.h as f32 * scale),
                );
                let selected = self.selected == Some(i);
                let anim = ui.ctx().animate_bool(egui::Id::unique(("sel", i)), selected);
                let stroke_color = egui::Color32::from_rgba_unmultiplied(255, 230, 120, (120.0 + 135.0 * anim) as u8);
                let stroke_w = 1.5 + 1.5 * anim;
                if matches!(m.kind, ModuleKind::Container) {
                    if m.blur > 0.0 {
                        painter.rect_filled(mr, m.radius as f32 * scale, egui::Color32::from_white_alpha(40));
                    }
                    let fill = egui::Color32::from_rgba_unmultiplied(m.fill[0], m.fill[1], m.fill[2], m.fill[3]);
                    painter.rect_filled(mr, m.radius as f32 * scale, fill);
                    if m.border_width > 0.0 {
                        painter.rect_stroke(mr, m.radius as f32 * scale, egui::Stroke::new(m.border_width as f32 * scale, egui::Color32::from_rgba_unmultiplied(m.border_color[0], m.border_color[1], m.border_color[2], m.border_color[3])), egui::StrokeKind::Outside);
                    }
                }
                // Preview image/video content inside the module rect.
                if matches!(m.kind, ModuleKind::Image | ModuleKind::Video) {
                    if let Some(src) = &m.source {
                        let key = format!("{}|{}x{}", src, m.w, m.h);
                        let refresh = match self.preview_textures.get(&key) {
                            Some((_, t)) => matches!(m.kind, ModuleKind::Video) && t.elapsed() > std::time::Duration::from_millis(100),
                            None => true,
                        };
                        if refresh {
                            let img = if matches!(m.kind, ModuleKind::Video) {
                                load_video_frame(src, 0.0, m.w, m.h)
                            } else {
                                image::open(src).ok().map(|i| i.resize_to_fill(m.w as u32, m.h as u32, image::imageops::FilterType::Triangle).to_rgba8())
                            };
                            if let Some(img) = img {
                                let size = [img.width() as usize, img.height() as usize];
                                let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                                let tex = ui.ctx().load_texture(key.clone(), color, egui::TextureOptions::default());
                                self.preview_textures.insert(key.clone(), (tex, std::time::Instant::now()));
                            }
                        }
                        if let Some((tex, _)) = self.preview_textures.get(&key) {
                            painter.image(tex.id(), mr, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                        }
                    }
                }

                let overlay_text = match m.kind {
                    ModuleKind::Label => m.label.clone(),
                    ModuleKind::CpuName => "CPU".to_string(),
                    ModuleKind::CpuUsage => format!("{:.0}%", 0.0),
                    ModuleKind::CpuTemp => "—".to_string(),
                    ModuleKind::GpuName => "GPU".to_string(),
                    ModuleKind::GpuUsage => format!("{:.0}%", 0.0),
                    ModuleKind::GpuTemp => "—".to_string(),
                    ModuleKind::RamUsage => format!("{:.0}%", 0.0),
                    ModuleKind::RamSpace => "0 / 0 GB".to_string(),
                    ModuleKind::DiskUsage => format!("{:.0}%", 0.0),
                    ModuleKind::DiskSpace => "0 / 0 GB".to_string(),
                    ModuleKind::Weather => String::new(),
                    ModuleKind::WeatherIcon => String::new(),
                    ModuleKind::WeatherTemp => "°C".to_string(),
                    ModuleKind::WeatherDesc => "Clear".to_string(),
                    ModuleKind::WeatherForecast => "Forecast".to_string(),
                    ModuleKind::MediaCover => String::new(),
                    ModuleKind::MediaTitle => "Title".to_string(),
                    ModuleKind::MediaArtist => "Artist".to_string(),
                    ModuleKind::MediaSeekbar => String::new(),
                    ModuleKind::Image => String::new(),
                    ModuleKind::Video => String::new(),
                    ModuleKind::Clock => "00:00".to_string(),
                    ModuleKind::Date => "Date".to_string(),
                    ModuleKind::MediaPlayer => "Media".to_string(),
                    _ => String::new(),
                };
                if !overlay_text.is_empty() {
                    painter.text(mr.center(), egui::Align2::CENTER_CENTER, &overlay_text, egui::FontId::proportional(m.font_size * scale), egui::Color32::from_rgba_unmultiplied(m.color[0], m.color[1], m.color[2], m.color[3]));
                }
                painter.rect_stroke(mr, m.radius as f32 * scale, egui::Stroke::new(stroke_w, stroke_color), egui::StrokeKind::Outside);
            }

            if !ui.input(|i| i.pointer.any_down()) {
                self.drag = None;
                self.resize = None;
            }
            if let Some(pos) = response.interact_pointer_pos() {
                let canvas_pos = pos - rect.min;
                let disp = egui::vec2(canvas_pos.x / scale, canvas_pos.y / scale);
                if let Some((_, left, right, top, bottom, ..)) = self.resize {
                    if (left && top) || (right && bottom) {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                    } else if (right && top) || (left && bottom) {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNeSw);
                    } else if left || right {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeEast);
                    } else if top || bottom {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeSouth);
                    }
                }
                if self.drag.is_none() && self.resize.is_none() {
                    for m in &self.cfg.modules {
                        if disp.x >= m.x as f32 - 8.0 && disp.x <= (m.x + m.w) as f32 + 8.0 && disp.y >= m.y as f32 - 8.0 && disp.y <= (m.y + m.h) as f32 + 8.0 {
                            let near_left = disp.x <= m.x as f32 + 16.0;
                            let near_right = disp.x >= (m.x + m.w) as f32 - 16.0;
                            let near_top = disp.y <= m.y as f32 + 16.0;
                            let near_bottom = disp.y >= (m.y + m.h) as f32 - 16.0;
                            if (near_left && near_top) || (near_right && near_bottom) {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                            } else if (near_right && near_top) || (near_left && near_bottom) {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNeSw);
                            } else if near_left || near_right {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeEast);
                            } else if near_top || near_bottom {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeSouth);
                            }
                        }
                    }
                }
                if self.drag.is_none() && self.resize.is_none() && ui.input(|i| i.pointer.primary_pressed()) {
                    for i in self.z_order_indices() {
                        let m = &self.cfg.modules[i];
                        if disp.x >= m.x as f32 - 8.0 && disp.x <= (m.x + m.w) as f32 + 8.0 && disp.y >= m.y as f32 - 8.0 && disp.y <= (m.y + m.h) as f32 + 8.0 {
                            let near_left = disp.x <= m.x as f32 + 16.0;
                            let near_right = disp.x >= (m.x + m.w) as f32 - 16.0;
                            let near_top = disp.y <= m.y as f32 + 16.0;
                            let near_bottom = disp.y >= (m.y + m.h) as f32 - 16.0;
                            if near_left || near_right || near_top || near_bottom {
                                self.resize = Some((i, near_left, near_right, near_top, near_bottom, m.x, m.y, m.w, m.h));
                                self.drag = None;
                            } else {
                                self.drag = Some((i, egui::vec2(disp.x - m.x as f32, disp.y - m.y as f32)));
                                self.resize = None;
                            }
                            self.selected = Some(i);
                            break;
                        }
                    }
                }
                if self.resize.is_none() {
                    if let Some((idx, off)) = self.drag {
                        self.cfg.modules[idx].x = (disp.x - off.x) as i32;
                        self.cfg.modules[idx].y = (disp.y - off.y) as i32;
                    }
                }
                if response.dragged() {
                    if let Some((idx, left, right, top, bottom, ox, oy, ow, oh)) = self.resize {
                        let mut x = ox;
                        let mut y = oy;
                        let mut w = ow;
                        let mut h = oh;
                        if left { w = (ox + ow - disp.x as i32).max(40); x = ox + ow - w; }
                        if right { w = (disp.x as i32 - ox).max(40); }
                        if top { h = (oy + oh - disp.y as i32).max(40); y = oy + oh - h; }
                        if bottom { h = (disp.y as i32 - oy).max(40); }
                        self.cfg.modules[idx].x = x;
                        self.cfg.modules[idx].y = y;
                        self.cfg.modules[idx].w = w;
                        self.cfg.modules[idx].h = h;
                    }
                }
            }
            if response.drag_stopped() {
                self.drag = None;
                self.resize = None;
            }
            if response.clicked() {
                self.show_add = false;
                let mut hit = false;
                if let Some(pos) = response.interact_pointer_pos() {
                    let canvas_pos = pos - rect.min;
                    let disp = egui::vec2(canvas_pos.x / scale, canvas_pos.y / scale);
                    for i in self.z_order_indices() {
                        let m = &self.cfg.modules[i];
                        if disp.x >= m.x as f32 - 8.0 && disp.x <= (m.x + m.w) as f32 + 8.0 && disp.y >= m.y as f32 - 8.0 && disp.y <= (m.y + m.h) as f32 + 8.0 {
                            hit = true;
                            self.selected = Some(i);
                            break;
                        }
                    }
                }
                if !hit {
                    self.selected = None;
                }
            }
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 760.0]).with_title("Mars Display Editor"),
        ..Default::default()
    };
    eframe::run_native("Mars Display Editor", options, Box::new(|cc| Ok(Box::new(EditorApp::new(cc)))))
}
