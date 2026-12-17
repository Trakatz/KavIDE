//! Search across files (Ctrl+Shift+F).

use crate::icons;
use crate::theme::Theme;
use egui::{Align2, FontId, Pos2, RichText, Sense, Vec2};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

pub struct FileHit {
    pub path: PathBuf,
    pub lines: Vec<(usize, usize, usize, String)>, // line(0-based), col start (chars), col end, text
    pub collapsed: bool,
}

pub struct Search {
    pub query: String,
    pub replace: String,
    pub include: String,
    pub exclude: String,
    pub case: bool,
    pub word: bool,
    pub regex: bool,
    pub show_replace: bool,
    pub show_details: bool,
    pub results: Vec<FileHit>,
    pub running: Option<Receiver<Option<FileHit>>>,
    pub status: String,
    pub focus: bool,
    last_key: String,
}

pub enum Action {
    Open(PathBuf, usize, usize, usize),
    Replaced(Vec<PathBuf>),
}

impl Search {
    pub fn new() -> Self {
        Search {
            query: String::new(),
            replace: String::new(),
            include: String::new(),
            exclude: String::new(),
            case: false,
            word: false,
            regex: false,
            show_replace: false,
            show_details: false,
            results: Vec::new(),
            running: None,
            status: String::new(),
            focus: false,
            last_key: String::new(),
        }
    }

    fn regex(&self) -> Option<regex::Regex> {
        if self.query.is_empty() {
            return None;
        }
        let mut p = if self.regex { self.query.clone() } else { regex::escape(&self.query) };
        if self.word {
            p = format!(r"\b{p}\b");
        }
        regex::RegexBuilder::new(&p).case_insensitive(!self.case).build().ok()
    }

    pub fn start(&mut self, root: &Path, exclude_names: &[String], ctx: &egui::Context) {
        self.results.clear();
        let Some(re) = self.regex() else {
            self.status = if self.query.is_empty() { String::new() } else { "Invalid regular expression".into() };
            self.running = None;
            return;
        };
        let (tx, rx) = channel();
        self.running = Some(rx);
        self.status = "Searching...".into();
        let root = root.to_path_buf();
        let mut excl: Vec<String> = exclude_names.to_vec();
        excl.extend(["node_modules", "target", "out", "build", ".idea", ".gradle", "jdk"].iter().map(|s| s.to_string()));
        excl.extend(self.exclude.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
        let include: Vec<String> = self.include.split(',').map(|s| s.trim().trim_start_matches('*').to_lowercase()).filter(|s| !s.is_empty()).collect();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut stack = vec![root];
            let mut files = 0;
            while let Some(d) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(&d) else { continue };
                let mut entries: Vec<_> = rd.flatten().collect();
                entries.sort_by_key(|e| e.file_name());
                for e in entries.into_iter().rev() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if excl.iter().any(|x| *x == name) {
                        continue;
                    }
                    let p = e.path();
                    if p.is_dir() {
                        stack.push(p);
                        continue;
                    }
                    if !include.is_empty() && !include.iter().any(|inc| name.to_lowercase().ends_with(inc.as_str()) || name.to_lowercase().contains(inc.as_str())) {
                        continue;
                    }
                    let Ok(meta) = e.metadata() else { continue };
                    if meta.len() > 5_000_000 {
                        continue;
                    }
                    let Ok(bytes) = std::fs::read(&p) else { continue };
                    if bytes.iter().take(4000).any(|b| *b == 0) {
                        continue;
                    }
                    let text = String::from_utf8_lossy(&bytes);
                    let mut lines = Vec::new();
                    for (li, line) in text.lines().enumerate() {
                        for m in re.find_iter(line) {
                            let cs = line[..m.start()].chars().count();
                            let ce = cs + line[m.start()..m.end()].chars().count();
                            lines.push((li, cs, ce, line.to_string()));
                            if lines.len() > 500 {
                                break;
                            }
                        }
                    }
                    files += 1;
                    if !lines.is_empty() {
                        if tx.send(Some(FileHit { path: p, lines, collapsed: false })).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                    }
                    if files > 50_000 {
                        break;
                    }
                }
            }
            let _ = tx.send(None);
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        let mut done = false;
        if let Some(rx) = &self.running {
            while let Ok(m) = rx.try_recv() {
                match m {
                    Some(h) => self.results.push(h),
                    None => done = true,
                }
            }
        }
        if done {
            self.running = None;
            let n: usize = self.results.iter().map(|f| f.lines.len()).sum();
            self.status = if n == 0 { "No results found.".into() } else { format!("{n} results in {} files", self.results.len()) };
        }
    }

    fn replace_all(&mut self) -> Vec<PathBuf> {
        let Some(re) = self.regex() else { return Vec::new() };
        let mut changed = Vec::new();
        for f in &self.results {
            if let Ok(t) = std::fs::read_to_string(&f.path) {
                let n = re.replace_all(&t, self.replace.as_str()).to_string();
                if n != t && std::fs::write(&f.path, n).is_ok() {
                    changed.push(f.path.clone());
                }
            }
        }
        self.results.clear();
        self.status = format!("Replaced in {} files.", changed.len());
        changed
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, theme: &Theme, root: Option<&Path>, exclude_names: &[String]) -> Vec<Action> {
        self.poll();
        let mut actions = Vec::new();
        let Some(root) = root else {
            ui.add_space(8.0);
            ui.label(RichText::new("Open a folder to search in files.").color(theme.c("descriptionForeground")));
            return actions;
        };
        let w = ui.available_width() - 8.0;
        let mut go = false;
        ui.horizontal(|ui| {
            let chev = if self.show_replace { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
            if ui.add(egui::Button::new(chev).frame(false)).on_hover_text("Toggle Replace").clicked() {
                self.show_replace = !self.show_replace;
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search").desired_width(w - 100.0).margin(egui::Margin::symmetric(4, 3)));
                    if self.focus {
                        r.request_focus();
                        self.focus = false;
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        go = true;
                    }
                    for (flag, ic, tip) in [(&mut self.case, icons::CASE_SENSITIVE, "Match Case"), (&mut self.word, icons::WHOLE_WORD, "Match Whole Word"), (&mut self.regex, icons::REGEX, "Use Regular Expression")] {
                        let b = ui.add(egui::Button::new(RichText::new(ic).size(14.0)).frame(*flag).selected(*flag)).on_hover_text(tip);
                        if b.clicked() {
                            *flag = !*flag;
                            go = true;
                        }
                    }
                });
                if self.show_replace {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.replace).hint_text("Replace").desired_width(w - 100.0).margin(egui::Margin::symmetric(4, 3)));
                        if ui.add_enabled(!self.results.is_empty(), egui::Button::new(RichText::new(icons::REPLACE_ALL).size(14.0))).on_hover_text("Replace All").clicked() {
                            let ch = self.replace_all();
                            actions.push(Action::Replaced(ch));
                        }
                    });
                }
            });
        });
        ui.horizontal(|ui| {
            ui.add_space(22.0);
            if ui.add(egui::Button::new(RichText::new(icons::ELLIPSIS).size(13.0)).frame(false)).on_hover_text("Toggle Search Details").clicked() {
                self.show_details = !self.show_details;
            }
        });
        if self.show_details {
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("files to include").size(11.0));
                    if ui.add(egui::TextEdit::singleline(&mut self.include).hint_text("e.g. .java, .xml").desired_width(w - 30.0)).lost_focus() {
                        go = true;
                    }
                    ui.label(RichText::new("files to exclude").size(11.0));
                    if ui.add(egui::TextEdit::singleline(&mut self.exclude).hint_text("e.g. test, docs").desired_width(w - 30.0)).lost_focus() {
                        go = true;
                    }
                });
            });
        }
        // search as you type (debounced by key change)
        let key = format!("{}|{}|{}|{}|{}|{}", self.query, self.case, self.word, self.regex, self.include, self.exclude);
        if key != self.last_key {
            self.last_key = key;
            go = true;
        }
        if go {
            self.start(root, exclude_names, ui.ctx());
        }
        ui.add_space(4.0);
        if !self.status.is_empty() {
            ui.label(RichText::new(&self.status).size(11.5).color(theme.c("descriptionForeground")));
        }
        ui.add_space(2.0);
        let row_h = 22.0;
        let fg = theme.c("sideBar.foreground");
        let hl_bg = theme.c("editor.findMatchHighlightBackground");
        egui::ScrollArea::vertical().id_salt("search-results").auto_shrink([false, false]).show(ui, |ui| {
            let width = ui.available_width();
            for f in self.results.iter_mut() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 0.0, theme.c("list.hoverBackground"));
                }
                let chev = if f.collapsed { icons::CHEVRON_RIGHT } else { icons::CHEVRON_DOWN };
                ui.painter().text(Pos2::new(rect.left() + 4.0, rect.center().y), Align2::LEFT_CENTER, chev, FontId::proportional(14.0), fg);
                let name = f.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let (ic, col) = icons::file_icon(&name);
                ui.painter().text(Pos2::new(rect.left() + 22.0, rect.center().y), Align2::LEFT_CENTER, ic, FontId::proportional(14.0), col);
                let r = ui.painter().text(Pos2::new(rect.left() + 40.0, rect.center().y), Align2::LEFT_CENTER, &name, FontId::proportional(13.0), fg);
                let rel = crate::paths::relative(f.path.parent().unwrap_or(Path::new("")), Some(root));
                ui.painter().with_clip_rect(rect).text(Pos2::new(r.right() + 8.0, rect.center().y), Align2::LEFT_CENTER, rel, FontId::proportional(11.5), theme.c("descriptionForeground"));
                let badge = f.lines.len().to_string();
                let br = Pos2::new(rect.right() - 14.0, rect.center().y);
                ui.painter().circle_filled(br, 9.0, theme.c("badge.background"));
                ui.painter().text(br, Align2::CENTER_CENTER, badge, FontId::proportional(10.5), theme.c("badge.foreground"));
                if resp.clicked() {
                    f.collapsed = !f.collapsed;
                }
                if f.collapsed {
                    continue;
                }
                for (li, cs, ce, text) in f.lines.iter() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(rect, 0.0, theme.c("list.hoverBackground"));
                    }
                    // show context around the match
                    let chars: Vec<char> = text.chars().collect();
                    let from = cs.saturating_sub(20);
                    let pre: String = chars[from..*cs.min(&chars.len())].iter().collect();
                    let mid: String = chars[(*cs).min(chars.len())..(*ce).min(chars.len())].iter().collect();
                    let post: String = chars[(*ce).min(chars.len())..].iter().take(80).collect();
                    let mut job = egui::text::LayoutJob::default();
                    let font = FontId::proportional(12.5);
                    job.append(pre.trim_start(), 0.0, egui::TextFormat { font_id: font.clone(), color: fg, ..Default::default() });
                    job.append(&mid, 0.0, egui::TextFormat { font_id: font.clone(), color: fg, background: hl_bg, ..Default::default() });
                    job.append(&post, 0.0, egui::TextFormat { font_id: font, color: fg, ..Default::default() });
                    let g = ui.fonts(|fo| fo.layout_job(job));
                    ui.painter().with_clip_rect(rect).galley(Pos2::new(rect.left() + 40.0, rect.center().y - g.size().y / 2.0), g, fg);
                    if resp.clicked() {
                        actions.push(Action::Open(f.path.clone(), *li, *cs, *ce));
                    }
                }
            }
        });
        actions
    }
}
