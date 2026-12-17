//! Scripted self-test (KAV_SELFTEST="folder:PATH;open:FILE;cmd:ID;type:TEXT;wait:SECS;shot:PNG;quit").
//! Used for automated screenshots of the running IDE.

use crate::app::App;
use std::path::PathBuf;

pub struct SelfTest {
    steps: Vec<(String, String)>,
    next_at: f64,
    waiting_shot: Option<PathBuf>,
    /// pause between steps (gap:SECS)
    gap: f64,
    /// screen recording into ffmpeg (rec:OUT.mp4 ... stoprec), for demo videos
    rec: Option<Rec>,
    shot_pending: bool,
}

struct Rec {
    out: String,
    start: f64,
    written: u64,
    child: Option<(std::process::Child, std::process::ChildStdin)>,
}

impl Rec {
    /// Writes the frame as often as needed to keep a steady 30 fps timeline.
    fn feed(&mut self, t: f64, img: &egui::ColorImage) {
        if self.child.is_none() {
            let ff = std::env::var("KAV_FFMPEG").unwrap_or_else(|_| "ffmpeg".into());
            let size = format!("{}x{}", img.width(), img.height());
            let spawned = std::process::Command::new(ff)
                .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", "30", "-i", "-"])
                .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "14", "-pix_fmt", "yuv420p", &self.out])
                .stdin(std::process::Stdio::piped())
                .spawn();
            match spawned {
                Ok(mut c) => {
                    let stdin = c.stdin.take().expect("stdin");
                    self.child = Some((c, stdin));
                    self.start = t;
                }
                Err(e) => {
                    eprintln!("[selftest] rec: cannot start ffmpeg: {e}");
                    return;
                }
            }
        }
        let mut bytes = Vec::with_capacity(img.pixels.len() * 4);
        for p in &img.pixels {
            bytes.extend_from_slice(&p.to_array());
        }
        let target = ((t - self.start) * 30.0).floor() as u64 + 1;
        if let Some((_, w)) = self.child.as_mut() {
            use std::io::Write;
            while self.written < target {
                if w.write_all(&bytes).is_err() {
                    break;
                }
                self.written += 1;
            }
        }
    }

    fn finish(mut self) {
        if let Some((mut c, w)) = self.child.take() {
            drop(w);
            let _ = c.wait();
        }
        eprintln!("[selftest] rec done: {} ({} frames)", self.out, self.written);
    }
}

impl SelfTest {
    pub fn from_env() -> Option<SelfTest> {
        let s = std::env::var("KAV_SELFTEST").ok()?;
        let steps = s
            .split(";;")
            .filter(|x| !x.trim().is_empty())
            .map(|x| {
                let (a, b) = x.split_once(':').unwrap_or((x, ""));
                (a.trim().to_string(), b.to_string())
            })
            .collect();
        Some(SelfTest { steps, next_at: 1.5, waiting_shot: None, gap: 0.4, rec: None, shot_pending: false })
    }

    pub fn tick(&mut self, app: &mut App, ctx: &egui::Context) {
        // collect screenshot results (single shots and recording frames)
        let t = ctx.input(|i| i.time);
        if self.shot_pending {
            let img = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })
            });
            if let Some(img) = img {
                self.shot_pending = false;
                if let Some(path) = self.waiting_shot.take() {
                    let _ = std::fs::write(&path, png(img.width() as u32, img.height() as u32, &img.pixels));
                }
                if let Some(r) = self.rec.as_mut() {
                    r.feed(t, &img);
                }
            } else if self.waiting_shot.is_some() {
                ctx.request_repaint();
                return;
            }
        }
        if self.rec.is_some() && !self.shot_pending {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            self.shot_pending = true;
        }
        if self.rec.is_some() {
            ctx.request_repaint();
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        if t < self.next_at || self.steps.is_empty() {
            return;
        }
        let (k, v) = self.steps.remove(0);
        eprintln!("[selftest] {t:.1} {k} {v}");
        self.next_at = t + self.gap;
        match k.as_str() {
            "folder" => app.open_folder(std::path::Path::new(&v)),
            "open" => {
                app.open_file(std::path::Path::new(&v), false);
            }
            "cmd" => app.pending_cmds.push(v),
            "listen" => app.controls.listening = Some(v),
            "focus" => {
                if let Some(d) = app.active_doc_mut() {
                    d.focus = true;
                }
            }
            "mouse" => {
                // mouse:x,y moves the pointer (in points)
                let mut it = v.split(',').filter_map(|n| n.trim().parse::<f32>().ok());
                if let (Some(x), Some(y)) = (it.next(), it.next()) {
                    app.inject.push(egui::Event::PointerMoved(egui::pos2(x, y)));
                }
            }
            "click" | "rclick" => {
                // click:x,y / rclick:x,y  press + release at a point
                let mut it = v.split(',').filter_map(|n| n.trim().parse::<f32>().ok());
                if let (Some(x), Some(y)) = (it.next(), it.next()) {
                    let pos = egui::pos2(x, y);
                    let button = if k == "rclick" { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                    app.inject.push(egui::Event::PointerMoved(pos));
                    app.inject.push(egui::Event::PointerButton { pos, button, pressed: true, modifiers: Default::default() });
                    app.inject.push(egui::Event::PointerButton { pos, button, pressed: false, modifiers: Default::default() });
                }
            }
            "down" | "up" => {
                // down:x,y / up:x,y  press or release the left button (drag = down, mouse..., up)
                let mut it = v.split(',').filter_map(|n| n.trim().parse::<f32>().ok());
                if let (Some(x), Some(y)) = (it.next(), it.next()) {
                    let pos = egui::pos2(x, y);
                    app.inject.push(egui::Event::PointerMoved(pos));
                    app.inject.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: k == "down", modifiers: Default::default() });
                }
            }
            "type" => {
                // '~' stands for Enter
                // {semi} = ';' (";;" separates the steps)
                for ch in v.replace('~', "\n").replace("{semi}", ";").chars() {
                    if ch == '\n' {
                        app.inject.push(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
                    } else {
                        app.inject.push(egui::Event::Text(ch.to_string()));
                    }
                }
            }
            "key" => {
                let mut m = egui::Modifiers::default();
                let mut key = None;
                for p in v.split('+') {
                    match p {
                        "ctrl" => { m.ctrl = true; m.command = true; }
                        "shift" => m.shift = true,
                        "alt" => m.alt = true,
                        k => key = egui::Key::from_name(k),
                    }
                }
                if let Some(key) = key {
                    app.inject.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m });
                    app.inject.push(egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: m });
                }
            }
            // clipboard events as winit sends them for Ctrl+C / Ctrl+X / Ctrl+V
            "copy" => app.inject.push(egui::Event::Copy),
            "cut" => app.inject.push(egui::Event::Cut),
            "paste" => app.inject.push(egui::Event::Paste(if v.is_empty() { "x".into() } else { v.to_string() })),
            "termtype" => {
                if let Some(t) = app.terminals.get_mut(app.active_term) {
                    t.write(v.replace('~', "\r").replace("{semi}", ";").as_bytes());
                }
            }
            "termdump" => {
                if let Some(t) = app.terminals.get(app.active_term) {
                    let _ = std::fs::write(&v, t.screen_text());
                }
            }
            "wait" => self.next_at = t + v.parse::<f64>().unwrap_or(1.0),
            "shot" => {
                if !self.shot_pending {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                    self.shot_pending = true;
                }
                self.waiting_shot = Some(PathBuf::from(v));
            }
            "gap" => self.gap = v.parse::<f64>().unwrap_or(0.4),
            "rec" => self.rec = Some(Rec { out: v, start: t, written: 0, child: None }),
            "stoprec" => {
                if let Some(r) = self.rec.take() {
                    r.finish();
                }
            }
            "quit" => {
                if let Some(r) = self.rec.take() {
                    r.finish();
                }
                app.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {}
        }
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// Minimal PNG encoder (uncompressed deflate blocks).
fn png(w: u32, h: u32, px: &[egui::Color32]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * h * 4 + h) as usize);
    for y in 0..h as usize {
        raw.push(0);
        for x in 0..w as usize {
            let c = px[y * w as usize + x];
            raw.extend_from_slice(&[c.r(), c.g(), c.b(), 255]);
        }
    }
    let mut z = vec![0x78, 0x01];
    let chunks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, ch) in chunks.iter().enumerate() {
        z.push(if i == chunks.len() - 1 { 1 } else { 0 });
        let l = ch.len() as u16;
        z.extend_from_slice(&l.to_le_bytes());
        z.extend_from_slice(&(!l).to_le_bytes());
        z.extend_from_slice(ch);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut chunk = |ty: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = ty.to_vec();
        c.extend_from_slice(data);
        out.extend_from_slice(&c);
        out.extend_from_slice(&crc32(&c).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}
