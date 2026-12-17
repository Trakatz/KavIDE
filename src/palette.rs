//! Quick input / command palette (Ctrl+Shift+P, Ctrl+P, Ctrl+G, theme picker, ...).

use crate::completion::fuzzy;
use crate::theme::Theme;
use egui::{Align2, FontId, Id, Key, Pos2, Rect, Sense, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Commands,
    Files,
    GotoLine,
    Themes,
    Languages,
    MainClass,
    Symbols,
    Pick(u32),
}

#[derive(Clone, Debug)]
pub struct PItem {
    pub id: String,
    pub label: String,
    pub detail: String,
    pub right: String,
    pub icon: String,
    pub icon_color: Option<egui::Color32>,
    pub separator: Option<String>,
}

impl PItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        PItem { id: id.into(), label: label.into(), detail: String::new(), right: String::new(), icon: String::new(), icon_color: None, separator: None }
    }
}

pub enum Result {
    None,
    /// Selection changed (for live preview of themes)
    Preview(Mode, String),
    Accept(Mode, String, String),
    GotoLine(usize, Option<usize>),
    Cancel(Mode),
    /// User typed '>' in files mode etc.
    SwitchMode(Mode),
}

pub struct Palette {
    pub open: bool,
    pub mode: Mode,
    pub query: String,
    pub placeholder: String,
    pub items: Vec<PItem>,
    filtered: Vec<(usize, Vec<usize>)>,
    selected: usize,
    scroll: usize,
    focus: bool,
    last_query: String,
    dirty: bool,
}

impl Palette {
    pub fn new() -> Self {
        Palette { open: false, mode: Mode::Commands, query: String::new(), placeholder: String::new(), items: Vec::new(), filtered: Vec::new(), selected: 0, scroll: 0, focus: false, last_query: String::from("\u{0}"), dirty: true }
    }

    pub fn show_mode(&mut self, mode: Mode, items: Vec<PItem>, placeholder: &str, query: &str) {
        self.open = true;
        self.mode = mode;
        self.items = items;
        self.placeholder = placeholder.to_string();
        self.query = query.to_string();
        self.selected = 0;
        self.scroll = 0;
        self.focus = true;
        self.dirty = true;
    }

    pub fn select_id(&mut self, id: &str) {
        self.refilter();
        if let Some(p) = self.filtered.iter().position(|(i, _)| self.items[*i].id == id) {
            self.selected = p;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    fn refilter(&mut self) {
        if !self.dirty && self.last_query == self.query {
            return;
        }
        self.dirty = false;
        self.last_query = self.query.clone();
        let q = match self.mode {
            Mode::Commands => self.query.trim_start_matches('>').trim().to_string(),
            _ => self.query.trim().to_string(),
        };
        let mut v: Vec<(usize, Vec<usize>, i32)> = Vec::new();
        for (i, it) in self.items.iter().enumerate() {
            if q.is_empty() {
                v.push((i, Vec::new(), 0));
                continue;
            }
            // match words separately (like VS Code: "save all" matches "File: Save All")
            let mut total = 0;
            let mut pos_all = Vec::new();
            let mut ok = true;
            for word in q.split_whitespace() {
                match best_match(word, &it.label) {
                    Some((s, p)) => {
                        total += s;
                        pos_all.extend(p);
                    }
                    None => {
                        if fuzzy(word, &it.detail).is_some() || it.id.to_lowercase().contains(&word.to_lowercase()) {
                            total += 1;
                        } else {
                            ok = false;
                            break;
                        }
                    }
                }
            }
            if ok {
                v.push((i, pos_all, total));
            }
        }
        if !q.is_empty() {
            v.sort_by(|a, b| b.2.cmp(&a.2).then(self.items[a.0].label.len().cmp(&self.items[b.0].label.len())));
        }
        self.filtered = v.into_iter().map(|(i, p, _)| (i, p)).collect();
        if self.selected >= self.filtered.len() {
            self.selected = 0;
        }
        self.scroll = 0;
    }

    pub fn ui(&mut self, ctx: &egui::Context, theme: &Theme, top: f32) -> Result {
        if !self.open {
            return Result::None;
        }
        let mut result = Result::None;
        let screen = ctx.screen_rect();
        let w = (screen.width() * 0.6).clamp(360.0, 640.0);
        let x = screen.center().x - w / 2.0;
        let id = Id::new("kav-palette-input");
        let prev_selected = self.selected;

        // keyboard navigation (consumed before the text field sees it)
        let (down, up, enter, esc, pgdn, pgup) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, Key::Enter),
                i.consume_key(egui::Modifiers::NONE, Key::Escape),
                i.consume_key(egui::Modifiers::NONE, Key::PageDown),
                i.consume_key(egui::Modifiers::NONE, Key::PageUp),
            )
        });
        self.refilter();
        let n = self.filtered.len();
        let max_rows = 14usize;
        if n > 0 {
            if down {
                self.selected = (self.selected + 1) % n;
            }
            if up {
                self.selected = (self.selected + n - 1) % n;
            }
            if pgdn {
                self.selected = (self.selected + max_rows).min(n - 1);
            }
            if pgup {
                self.selected = self.selected.saturating_sub(max_rows);
            }
        }
        if esc {
            self.open = false;
            return Result::Cancel(self.mode);
        }

        let row_h = 24.0;
        let mut clicked: Option<usize> = None;
        egui::Area::new(Id::new("kav-palette")).order(egui::Order::Foreground).fixed_pos(Pos2::new(x, top + 6.0)).show(ctx, |ui| {
            let frame = egui::Frame::new()
                .fill(theme.c("quickInput.background"))
                .stroke(Stroke::new(1.0, theme.c("editorWidget.border")))
                .corner_radius(6.0)
                .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 20, spread: 0, color: theme.c("widget.shadow") })
                .inner_margin(egui::Margin::same(6));
            frame.show(ui, |ui| {
                ui.set_width(w - 12.0);
                let te = egui::TextEdit::singleline(&mut self.query)
                    .id(id)
                    .hint_text(self.placeholder.as_str())
                    .desired_width(w - 12.0)
                    .margin(egui::Margin::symmetric(6, 4))
                    .font(FontId::proportional(14.0));
                let r = ui.add(te);
                if self.focus {
                    r.request_focus();
                    // put cursor at end
                    let nchars = self.query.chars().count();
                    let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
                    st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(nchars))));
                    st.store(ctx, id);
                    self.focus = false;
                } else if !r.has_focus() && !ui.ctx().memory(|m| m.focused().is_some()) {
                    r.request_focus();
                }
                if r.changed() {
                    self.selected = 0;
                    // mode switches by prefix (like VS Code)
                    if self.mode == Mode::Files {
                        if self.query.starts_with('>') {
                            result = Result::SwitchMode(Mode::Commands);
                        } else if self.query.starts_with(':') {
                            result = Result::SwitchMode(Mode::GotoLine);
                        } else if self.query.starts_with('@') {
                            result = Result::SwitchMode(Mode::Symbols);
                        }
                    } else if self.mode == Mode::Commands && !self.query.starts_with('>') {
                        result = Result::SwitchMode(Mode::Files);
                    }
                }
                self.refilter();
                let n = self.filtered.len();
                if self.mode == Mode::GotoLine {
                    let q = self.query.trim_start_matches(':').trim();
                    let mut parts = q.split([':', ',']);
                    let line = parts.next().and_then(|s| s.trim().parse::<usize>().ok());
                    let col = parts.next().and_then(|s| s.trim().parse::<usize>().ok());
                    ui.add_space(4.0);
                    let msg = match line {
                        Some(l) => format!("Go to line {l}{}.", col.map(|c| format!(", character {c}")).unwrap_or_default()),
                        None => self.placeholder.clone(),
                    };
                    ui.label(egui::RichText::new(msg).color(theme.c("descriptionForeground")));
                    if enter {
                        if let Some(l) = line {
                            self.open = false;
                            result = Result::GotoLine(l, col);
                        }
                    }
                    return;
                }
                ui.add_space(4.0);
                if self.selected < self.scroll {
                    self.scroll = self.selected;
                } else if self.selected >= self.scroll + max_rows {
                    self.scroll = self.selected + 1 - max_rows;
                }
                let visible = n.min(max_rows);
                if n == 0 {
                    ui.label(egui::RichText::new("No matching results").color(theme.c("descriptionForeground")));
                }
                let (list_rect, list_resp) = ui.allocate_exact_size(Vec2::new(w - 12.0, visible as f32 * row_h), Sense::click());
                if list_resp.hovered() {
                    let dy = ui.input(|i| i.raw_scroll_delta.y);
                    if dy != 0.0 && n > visible {
                        let steps = (-dy / row_h).round() as i64;
                        self.scroll = (self.scroll as i64 + steps).clamp(0, (n - visible) as i64) as usize;
                    }
                }
                let painter = ui.painter_at(list_rect.expand(2.0));
                for k in 0..visible {
                    let fi = self.scroll + k;
                    let Some((idx, pos)) = self.filtered.get(fi) else { break };
                    let it = &self.items[*idx];
                    let r = Rect::from_min_size(Pos2::new(list_rect.left(), list_rect.top() + k as f32 * row_h), Vec2::new(list_rect.width(), row_h));
                    let hovered = ui.rect_contains_pointer(r);
                    if fi == self.selected {
                        painter.rect_filled(r, 3.0, theme.c("quickInputList.focusBackground"));
                    } else if hovered {
                        painter.rect_filled(r, 3.0, theme.c("list.hoverBackground"));
                    }
                    if hovered && list_resp.clicked() {
                        clicked = Some(fi);
                    }
                    let mut x = r.left() + 8.0;
                    if !it.icon.is_empty() {
                        painter.text(Pos2::new(x + 8.0, r.center().y), Align2::CENTER_CENTER, &it.icon, FontId::proportional(15.0), it.icon_color.unwrap_or(theme.c("foreground")));
                        x += 22.0;
                    }
                    let mut job = egui::text::LayoutJob::default();
                    for (ci, ch) in it.label.chars().enumerate() {
                        let col = if pos.contains(&ci) { theme.c("list.highlightForeground") } else { theme.c("quickInput.foreground") };
                        job.append(&ch.to_string(), 0.0, egui::TextFormat { font_id: FontId::proportional(13.5), color: col, ..Default::default() });
                    }
                    let g = ui.fonts(|f| f.layout_job(job));
                    let gw = g.size().x;
                    painter.galley(Pos2::new(x, r.center().y - g.size().y / 2.0), g, theme.c("foreground"));
                    if !it.detail.is_empty() {
                        painter.text(Pos2::new(x + gw + 10.0, r.center().y), Align2::LEFT_CENTER, &it.detail, FontId::proportional(12.0), theme.c("descriptionForeground"));
                    }
                    if !it.right.is_empty() {
                        let rr = painter.text(Pos2::new(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, &it.right, FontId::proportional(11.5), theme.c("foreground"));
                        painter.rect_stroke(rr.expand2(Vec2::new(4.0, 2.0)), 3.0, Stroke::new(1.0, theme.c("badge.background")), egui::StrokeKind::Outside);
                    }
                    if let Some(sep) = &it.separator {
                        painter.text(Pos2::new(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, sep, FontId::proportional(11.5), theme.c("descriptionForeground"));
                    }
                }
            });
        });
        let choose = clicked.or(if enter { Some(self.selected) } else { None });
        if let Some(fi) = choose {
            if let Some((idx, _)) = self.filtered.get(fi) {
                let it = &self.items[*idx];
                self.open = false;
                return Result::Accept(self.mode, it.id.clone(), it.label.clone());
            }
        }
        if !matches!(result, Result::None) {
            return result;
        }
        if self.selected != prev_selected || clicked.is_some() {
            if let Some((idx, _)) = self.filtered.get(self.selected) {
                return Result::Preview(self.mode, self.items[*idx].id.clone());
            }
        }
        // click outside closes
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                let area = Rect::from_min_size(Pos2::new(x, top), Vec2::new(w, 60.0 + 14.0 * row_h));
                if !area.contains(p) {
                    self.open = false;
                    return Result::Cancel(self.mode);
                }
            }
        }
        Result::None
    }
}

fn best_match(word: &str, label: &str) -> Option<(i32, Vec<usize>)> {
    // try to match at each word start in the label for better results
    let mut best: Option<(i32, Vec<usize>)> = None;
    let chars: Vec<char> = label.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        let start = i == 0 || !chars[i - 1].is_alphanumeric() || (c.is_uppercase() && chars[i - 1].is_lowercase());
        if !start {
            continue;
        }
        let sub: String = chars[i..].iter().collect();
        if let Some((s, p)) = fuzzy(word, &sub) {
            let p: Vec<usize> = p.into_iter().map(|x| x + i).collect();
            let s = s - (i as i32 / 8);
            if best.as_ref().map(|b| s > b.0).unwrap_or(true) {
                best = Some((s, p));
            }
        }
    }
    best
}
