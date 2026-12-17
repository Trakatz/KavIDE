//! Integrated terminal: a real pseudo console (ConPTY on Windows) + VT100 emulation.

use crate::theme::Theme;
use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

pub struct Terminal {
    pub id: u64,
    pub title: String,
    pub icon: &'static str,
    parser: Arc<Mutex<vt100::Parser>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    pub exited: Arc<AtomicBool>,
    pub exit_code: Arc<AtomicI32>,
    rows: u16,
    cols: u16,
    scroll: usize,
    sel: Option<((u16, u16), (u16, u16))>,
    selecting: bool,
    pub keep_open_message: bool,
    /// The end of a keep-open child was already noticed (exit message printed).
    pub exit_seen: bool,
    /// folder the shell was started in (a folder can't be deleted while a shell sits in it)
    pub cwd: Option<std::path::PathBuf>,
}

pub struct Spawn {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    pub title: String,
    pub icon: &'static str,
}

/// Split a command line into args (handles double quotes).
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    let mut any = false;
    for c in s.chars() {
        match c {
            '"' => {
                q = !q;
                any = true;
            }
            ' ' | '\t' if !q => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            _ => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl Terminal {
    pub fn spawn(id: u64, sp: Spawn, scrollback: usize, ctx: &egui::Context) -> Result<Terminal, String> {
        let pty = native_pty_system();
        let size = PtySize { rows: 24, cols: 100, pixel_width: 0, pixel_height: 0 };
        let pair = pty.openpty(size).map_err(|e| format!("openpty: {e}"))?;
        let mut cmd = CommandBuilder::new(&sp.program);
        for a in &sp.args {
            cmd.arg(a);
        }
        if let Some(cwd) = &sp.cwd {
            cmd.cwd(cwd);
        }
        for (k, v) in &sp.env {
            cmd.env(k, v);
        }
        cmd.env("TERM", "xterm-256color");
        let child = pair.slave.spawn_command(cmd).map_err(|e| format!("Could not start '{}': {e}", sp.program))?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer: Arc<Mutex<Box<dyn Write + Send>>> = Arc::new(Mutex::new(pair.master.take_writer().map_err(|e| e.to_string())?));
        let w2 = writer.clone();
        let parser = Arc::new(Mutex::new(vt100::Parser::new(size.rows, size.cols, scrollback)));
        let exited = Arc::new(AtomicBool::new(false));
        let p2 = parser.clone();
        let ex2 = exited.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 16384];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if let Ok(mut p) = p2.lock() {
                            p.process(&buf[..n]);
                            // ConPTY asks for the cursor position (DSR) and blocks until it gets an answer
                            if buf[..n].windows(4).any(|w| w == [27u8, b'[', b'6', b'n']) {
                                let (r, c) = p.screen().cursor_position();
                                if let Ok(mut w) = w2.lock() {
                                    let reply = format!("{}[{};{}R", 27u8 as char, r + 1, c + 1);
                                    let _ = w.write_all(reply.as_bytes());
                                    let _ = w.flush();
                                }
                            }
                        }
                        ctx2.request_repaint();
                    }
                }
            }
            ex2.store(true, Ordering::SeqCst);
            ctx2.request_repaint();
        });
        let start_dir = sp.cwd.clone();
        Ok(Terminal {
            cwd: start_dir,
            id,
            title: sp.title,
            icon: sp.icon,
            parser,
            writer,
            master: pair.master,
            child,
            exited,
            exit_code: Arc::new(AtomicI32::new(i32::MIN)),
            rows: size.rows,
            cols: size.cols,
            scroll: 0,
            sel: None,
            selecting: false,
            keep_open_message: false,
            exit_seen: false,
        })
    }

    pub fn write(&mut self, data: &[u8]) {
        if self.scroll != 0 {
            self.scroll = 0;
            if let Ok(mut p) = self.parser.lock() {
                p.screen_mut().set_scrollback(0);
            }
        }
        if let Ok(mut w) = self.writer.lock() {
            let _ = w.write_all(data);
            let _ = w.flush();
        }
    }

    pub fn is_alive(&mut self) -> bool {
        if self.exit_code.load(Ordering::SeqCst) != i32::MIN {
            return false;
        }
        // ConPTY keeps the output pipe open after the child exits, so ask the process itself
        if let Ok(Some(st)) = self.child.try_wait() {
            self.exit_code.store(st.exit_code() as i32, Ordering::SeqCst);
            self.exited.store(true, Ordering::SeqCst);
            if self.keep_open_message {
                let msg = format!("\r\n\x1b[90m[Process exited with code {}]\x1b[0m\r\n", st.exit_code());
                if let Ok(mut p) = self.parser.lock() {
                    p.process(msg.as_bytes());
                }
            }
            return false;
        }
        !self.exited.load(Ordering::SeqCst)
    }

    /// Scroll back (+) or forward (-) by lines; 0 = live output.
    pub fn scroll_by(&mut self, lines: i64) {
        let new = (self.scroll as i64 + lines).max(0) as usize;
        if let Ok(mut p) = self.parser.lock() {
            p.screen_mut().set_scrollback(new);
            self.scroll = p.screen().scrollback();
        }
    }

    /// How many lines the view is scrolled back (0 = at the bottom).
    pub fn scrolled(&self) -> usize {
        self.scroll
    }

    /// The shell ended by itself (`exit`); run terminals keep their exit message.
    pub fn ended(&mut self) -> bool {
        !self.keep_open_message && !self.is_alive()
    }

    /// Visible text of the terminal (for the self test).
    pub fn screen_text(&self) -> String {
        self.parser.lock().map(|p| p.screen().contents()).unwrap_or_default()
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
    }

    pub fn clear(&mut self) {
        if let Ok(mut p) = self.parser.lock() {
            p.process(b"\x1b[2J\x1b[3J\x1b[H");
        }
        self.write(b"\x0c");
    }

    fn resize(&mut self, rows: u16, cols: u16) {
        if rows == self.rows && cols == self.cols || rows < 2 || cols < 10 {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        let _ = self.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
        if let Ok(mut p) = self.parser.lock() {
            p.screen_mut().set_size(rows, cols);
        }
    }

    fn selection_text(&self) -> String {
        let Some((a, b)) = self.sel else { return String::new() };
        let (s, e) = if a <= b { (a, b) } else { (b, a) };
        let p = self.parser.lock().unwrap();
        let scr = p.screen();
        let mut out = String::new();
        for r in s.0..=e.0 {
            let c0 = if r == s.0 { s.1 } else { 0 };
            let c1 = if r == e.0 { e.1 } else { self.cols.saturating_sub(1) };
            let mut line = String::new();
            for c in c0..=c1 {
                if let Some(cell) = scr.cell(r, c) {
                    let t = cell.contents();
                    line.push_str(if t.is_empty() { " " } else { &t });
                }
            }
            out.push_str(line.trim_end());
            if r != e.0 {
                out.push('\n');
            }
        }
        out
    }

    /// Screen content as cells (for the TUI mode, which draws everything itself).
    /// Resizes the pty to `rows` x `cols` first.
    pub fn cells(&mut self, rows: u16, cols: u16, theme: &Theme) -> (Vec<Vec<(String, Color32, Color32, bool)>>, (u16, u16)) {
        self.resize(rows.max(2), cols.max(10));
        let p = self.parser.lock().unwrap();
        let scr = p.screen();
        let bg = theme.c("terminal.background");
        let fg = theme.c("terminal.foreground");
        let to_color = |c: vt100::Color, default: Color32, bold: bool| -> Color32 {
            match c {
                vt100::Color::Default => default,
                vt100::Color::Idx(i) => theme.ansi(if bold && i < 8 { i + 8 } else { i }),
                vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
            }
        };
        let mut out = Vec::with_capacity(rows as usize);
        for r in 0..rows {
            let mut row = Vec::with_capacity(cols as usize);
            for c in 0..cols {
                match scr.cell(r, c) {
                    Some(cell) => {
                        let mut f = to_color(cell.fgcolor(), fg, cell.bold());
                        let mut b = to_color(cell.bgcolor(), bg, false);
                        if cell.inverse() {
                            std::mem::swap(&mut f, &mut b);
                        }
                        row.push((cell.contents().to_string(), f, b, cell.bold()));
                    }
                    None => row.push((String::new(), fg, bg, false)),
                }
            }
            out.push(row);
        }
        (out, scr.cursor_position())
    }

    /// Keyboard input from egui events (TUI mode).
    pub fn feed(&mut self, ctx: &egui::Context, events: &[egui::Event]) {
        let mut out: Vec<u8> = Vec::new();
        for ev in events {
            match ev {
                egui::Event::Text(t) => out.extend_from_slice(t.as_bytes()),
                egui::Event::Paste(t) => out.extend_from_slice(t.replace("\r\n", "\r").replace('\n', "\r").as_bytes()),
                egui::Event::Copy => out.push(0x03),
                egui::Event::Cut => out.push(0x18),
                // Shift+PageUp/PageDown: scroll back, like in Linux terminals
                egui::Event::Key { key: egui::Key::PageUp, pressed: true, modifiers, .. } if modifiers.shift => {
                    let page = self.rows.saturating_sub(2).max(1) as i64;
                    self.scroll_by(page);
                }
                egui::Event::Key { key: egui::Key::PageDown, pressed: true, modifiers, .. } if modifiers.shift => {
                    let page = self.rows.saturating_sub(2).max(1) as i64;
                    self.scroll_by(-page);
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    if let Some(b) = key_bytes(*key, *modifiers) {
                        out.extend_from_slice(&b);
                    }
                }
                _ => {}
            }
        }
        let _ = ctx;
        if !out.is_empty() {
            self.write(&out);
        }
    }

    /// Draw the terminal and handle input. Returns true if it has keyboard focus.
    pub fn ui(&mut self, ui: &mut egui::Ui, theme: &Theme, font_size: f32, focused: bool, copy_on_select: bool, bg_alpha: f32) -> egui::Response {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let font = FontId::monospace(font_size);
        let (cw, ch) = ui.fonts(|f| (f.glyph_width(&font, 'M'), (f.row_height(&font) * 1.1).round()));
        let pad = Vec2::new(10.0, 4.0);
        let cols = (((rect.width() - pad.x * 2.0 - 12.0) / cw).floor() as u16).max(10);
        let rows = (((rect.height() - pad.y * 2.0) / ch).floor() as u16).max(2);
        self.resize(rows, cols);
        let painter = ui.painter_at(rect);
        let bg = theme.c("terminal.background");
        let fg = theme.c("terminal.foreground");
        if bg_alpha > 0.0 {
            painter.rect_filled(rect, 0.0, bg.gamma_multiply(bg_alpha));
        }
        let origin = rect.min + pad;

        // mouse: selection + scroll
        let cell_at = |p: Pos2| -> (u16, u16) {
            let c = ((p.x - origin.x) / cw).floor().clamp(0.0, (cols - 1) as f32) as u16;
            let r = ((p.y - origin.y) / ch).floor().clamp(0.0, (rows - 1) as f32) as u16;
            (r, c)
        };
        if resp.drag_started() {
            if let Some(p) = resp.interact_pointer_pos() {
                let c = cell_at(p);
                self.sel = Some((c, c));
                self.selecting = true;
            }
        }
        if resp.dragged() && self.selecting {
            if let (Some(p), Some((a, _))) = (resp.interact_pointer_pos(), self.sel) {
                self.sel = Some((a, cell_at(p)));
            }
        }
        if resp.drag_stopped() {
            self.selecting = false;
            if copy_on_select {
                let t = self.selection_text();
                if !t.is_empty() {
                    ui.ctx().copy_text(t);
                }
            }
        }
        if resp.clicked() {
            self.sel = None;
        }
        if resp.secondary_clicked() {
            // right click: copy selection or paste (like Windows Terminal)
            let t = self.selection_text();
            if !t.is_empty() {
                ui.ctx().copy_text(t);
                self.sel = None;
            } else {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
        }
        if resp.hovered() {
            let dy = ui.input(|i| i.raw_scroll_delta.y);
            if dy != 0.0 {
                let lines = (dy / ch).round() as i64;
                let lines = if lines == 0 { dy.signum() as i64 } else { lines };
                self.scroll_by(lines * 3);
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }

        // keyboard
        if focused {
            let events = ui.input(|i| i.events.clone());
            let mut out: Vec<u8> = Vec::new();
            for ev in events {
                match ev {
                    egui::Event::Text(t) => out.extend_from_slice(t.as_bytes()),
                    egui::Event::Paste(t) => {
                        out.extend_from_slice(t.replace("\r\n", "\r").replace('\n', "\r").as_bytes());
                    }
                    egui::Event::Copy => {
                        let t = self.selection_text();
                        if !t.is_empty() {
                            ui.ctx().copy_text(t);
                            self.sel = None;
                        } else {
                            out.push(0x03);
                        }
                    }
                    egui::Event::Cut => out.push(0x18),
                    egui::Event::Key { key: egui::Key::PageUp, pressed: true, modifiers, .. } if modifiers.shift => {
                        let page = self.rows.saturating_sub(2).max(1) as i64;
                        self.scroll_by(page);
                    }
                    egui::Event::Key { key: egui::Key::PageDown, pressed: true, modifiers, .. } if modifiers.shift => {
                        let page = self.rows.saturating_sub(2).max(1) as i64;
                        self.scroll_by(-page);
                    }
                    egui::Event::Key { key, pressed: true, modifiers, .. } => {
                        if let Some(b) = key_bytes(key, modifiers) {
                            out.extend_from_slice(&b);
                        }
                    }
                    _ => {}
                }
            }
            if !out.is_empty() {
                self.sel = None;
                self.write(&out);
            }
        }

        // draw screen
        let p = self.parser.lock().unwrap();
        let scr = p.screen();
        let sel = self.sel.map(|(a, b)| if a <= b { (a, b) } else { (b, a) });
        let in_sel = |r: u16, c: u16| -> bool {
            match sel {
                Some((s, e)) => (r, c) >= s && (r, c) <= e,
                None => false,
            }
        };
        let sel_bg = theme.c("terminal.selectionBackground");
        let to_color = |c: vt100::Color, default: Color32, bold: bool| -> Color32 {
            match c {
                vt100::Color::Default => default,
                vt100::Color::Idx(i) => theme.ansi(if bold && i < 8 { i + 8 } else { i }),
                vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
            }
        };
        for r in 0..rows.min(scr.size().0) {
            let y = origin.y + r as f32 * ch;
            let mut job = egui::text::LayoutJob::default();
            let mut c = 0u16;
            while c < cols.min(scr.size().1) {
                let Some(cell) = scr.cell(r, c) else { break };
                if cell.is_wide_continuation() {
                    c += 1;
                    continue;
                }
                let mut f = to_color(cell.fgcolor(), fg, cell.bold());
                let mut b = to_color(cell.bgcolor(), bg, false);
                if cell.inverse() {
                    std::mem::swap(&mut f, &mut b);
                }
                let width = if cell.is_wide() { 2.0 } else { 1.0 };
                let x = origin.x + c as f32 * cw;
                if in_sel(r, c) {
                    painter.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(cw * width, ch)), 0.0, sel_bg);
                } else if b != bg {
                    painter.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(cw * width, ch)), 0.0, b);
                }
                let mut t = cell.contents();
                if t.is_empty() {
                    t = " ".into();
                }
                let fmt = egui::TextFormat {
                    font_id: font.clone(),
                    color: f,
                    italics: cell.italic(),
                    underline: if cell.underline() { Stroke::new(1.0, f) } else { Stroke::NONE },
                    ..Default::default()
                };
                if cell.is_wide() {
                    // draw wide chars individually to keep the grid
                    painter.text(Pos2::new(x, y + ch / 2.0), egui::Align2::LEFT_CENTER, &t, font.clone(), f);
                    job.append("  ", 0.0, egui::TextFormat { font_id: font.clone(), color: Color32::TRANSPARENT, ..Default::default() });
                } else {
                    job.append(&t, 0.0, fmt);
                }
                c += 1;
            }
            let galley = ui.fonts(|fo| fo.layout_job(job));
            painter.galley(Pos2::new(origin.x, y + (ch - galley.size().y) / 2.0), galley, fg);
        }
        // cursor
        if !scr.hide_cursor() && self.scroll == 0 && !self.exited.load(Ordering::SeqCst) {
            let (cr, cc) = scr.cursor_position();
            let x = origin.x + cc as f32 * cw;
            let y = origin.y + cr as f32 * ch;
            let cur = theme.c("terminalCursor.foreground");
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(cw, ch));
            if focused {
                painter.rect_filled(r, 0.0, cur.gamma_multiply(0.75));
            } else {
                painter.rect_stroke(r, 0.0, Stroke::new(1.0, cur), egui::StrokeKind::Inside);
            }
        }
        drop(p);
        if self.scroll > 0 {
            let txt = format!("\u{2191} {} lines", self.scroll);
            painter.text(rect.right_top() + Vec2::new(-14.0, 6.0), egui::Align2::RIGHT_TOP, txt, FontId::proportional(11.0), theme.c("descriptionForeground"));
        }
        resp
    }
}

fn key_bytes(key: egui::Key, m: egui::Modifiers) -> Option<Vec<u8>> {
    use egui::Key::*;
    let mod_param = 1 + (m.shift as u8) + 2 * (m.alt as u8) + 4 * (m.ctrl as u8);
    let csi = |c: &str| -> Vec<u8> {
        if mod_param > 1 {
            format!("\x1b[1;{mod_param}{c}").into_bytes()
        } else {
            format!("\x1b[{c}").into_bytes()
        }
    };
    let tilde = |n: u8| -> Vec<u8> {
        if mod_param > 1 { format!("\x1b[{n};{mod_param}~").into_bytes() } else { format!("\x1b[{n}~").into_bytes() }
    };
    Some(match key {
        Enter => b"\r".to_vec(),
        Backspace => {
            if m.ctrl {
                b"\x17".to_vec()
            } else {
                b"\x7f".to_vec()
            }
        }
        Tab => {
            if m.shift {
                b"\x1b[Z".to_vec()
            } else {
                b"\t".to_vec()
            }
        }
        Escape => b"\x1b".to_vec(),
        ArrowUp => csi("A"),
        ArrowDown => csi("B"),
        ArrowRight => csi("C"),
        ArrowLeft => csi("D"),
        Home => csi("H"),
        End => csi("F"),
        Insert => tilde(2),
        Delete => tilde(3),
        PageUp => tilde(5),
        PageDown => tilde(6),
        F1 => b"\x1bOP".to_vec(),
        F2 => b"\x1bOQ".to_vec(),
        F3 => b"\x1bOR".to_vec(),
        F4 => b"\x1bOS".to_vec(),
        F5 => tilde(15),
        F6 => tilde(17),
        F7 => tilde(18),
        F8 => tilde(19),
        F9 => tilde(20),
        F10 => tilde(21),
        F11 => tilde(23),
        F12 => tilde(24),
        _ => {
            if m.ctrl && !m.alt {
                let name = key.name();
                if name.len() == 1 {
                    let c = name.as_bytes()[0].to_ascii_lowercase();
                    if c.is_ascii_lowercase() {
                        // ctrl+c/x/v are delivered as Copy/Cut/Paste events
                        if c == b'c' || c == b'x' || c == b'v' {
                            return None;
                        }
                        return Some(vec![c - b'a' + 1]);
                    }
                }
                return match key {
                    OpenBracket => Some(vec![0x1b]),
                    Backslash => Some(vec![0x1c]),
                    CloseBracket => Some(vec![0x1d]),
                    Space => Some(vec![0]),
                    _ => None,
                };
            }
            return None;
        }
    })
}

/// Environment for terminals: portable JDK on PATH.
pub fn jdk_env(java_home_setting: &str) -> Vec<(String, String)> {
    let mut env = Vec::new();
    if let Some(jh) = crate::paths::jdk_home(java_home_setting) {
        let path = std::env::var("PATH").unwrap_or_default();
        let sep = if cfg!(windows) { ";" } else { ":" };
        env.push(("JAVA_HOME".into(), jh.display().to_string()));
        env.push(("PATH".into(), format!("{}{sep}{path}", jh.join("bin").display())));
    }
    env
}

pub fn default_shell_spawn(shell: &str, args: &str, cwd: Option<&Path>, env: Vec<(String, String)>) -> Spawn {
    let name = Path::new(shell).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| shell.to_string());
    Spawn {
        program: shell.to_string(),
        args: split_args(args),
        cwd: cwd.map(Path::to_path_buf),
        env,
        title: name,
        icon: crate::icons::TERMINAL,
    }
}
