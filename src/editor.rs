//! The code editor view: highlighting, gutter, minimap, guides, brackets, find widget,
//! diagnostics squiggles, autocompletion popup and editing commands.

use crate::completion;
use crate::document::{self as d, CompState, Document};
use crate::highlight;
use crate::icons;
use crate::java::{ClassInfo, JavaIndex, Severity};
use crate::theme::{Theme, Tok};
use egui::text::{CCursor, CCursorRange, LayoutJob, LayoutSection, TextFormat, TextWrapping};
use egui::text_edit::TextEditState;
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Id, Key, Modifiers, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::sync::Arc;

#[derive(Clone)]
pub struct EditorSettings {
    pub font_size: f32,
    pub line_height: f32,
    pub tab_size: usize,
    pub insert_spaces: bool,
    pub word_wrap: bool,
    pub line_numbers: u8, // 0 off, 1 on, 2 relative
    pub minimap: bool,
    pub minimap_scale: f32,
    pub render_ws: u8, // 0 none, 1 boundary, 2 all
    pub line_highlight: bool,
    pub indent_guides: bool,
    pub match_brackets: bool,
    pub rainbow: bool,
    pub auto_close: bool,
    pub auto_indent: bool,
    pub occurrences: bool,
    pub ruler: usize,
    pub cursor_style: u8, // 0 line, 1 block, 2 underline
    pub blink: bool,
    pub suggest_auto: bool,
    pub suggest_delay: f64,
    pub max_suggest: usize,
    pub scroll_beyond: bool,
    pub auto_import: bool,
    pub smooth_caret: f32, // animation seconds, 0 = off
    /// Extra space between the line numbers and the text (focus mode centering).
    pub pad_left: f32,
}

impl EditorSettings {
    pub fn from(s: &crate::settings::Settings) -> Self {
        EditorSettings {
            font_size: s.int("editor.fontSize") as f32,
            line_height: s.float("editor.lineHeight") as f32,
            tab_size: s.int("editor.tabSize").max(1) as usize,
            insert_spaces: s.bool("editor.insertSpaces"),
            word_wrap: s.str("editor.wordWrap") == "on",
            line_numbers: match s.str("editor.lineNumbers").as_str() {
                "off" => 0,
                "relative" => 2,
                _ => 1,
            },
            minimap: s.bool("editor.minimap.enabled"),
            minimap_scale: s.int("editor.minimap.scale") as f32,
            render_ws: match s.str("editor.renderWhitespace").as_str() {
                "all" => 2,
                "boundary" => 1,
                _ => 0,
            },
            line_highlight: s.bool("editor.renderLineHighlight"),
            indent_guides: s.bool("editor.guides.indentation"),
            match_brackets: s.bool("editor.matchBrackets"),
            rainbow: s.bool("editor.bracketPairColorization.enabled"),
            auto_close: s.bool("editor.autoClosingBrackets"),
            auto_indent: s.bool("editor.autoIndent"),
            occurrences: s.bool("editor.occurrencesHighlight"),
            ruler: s.int("editor.rulers").max(0) as usize,
            cursor_style: match s.str("editor.cursorStyle").as_str() {
                "block" => 1,
                "underline" => 2,
                _ => 0,
            },
            blink: s.bool("editor.cursorBlinking"),
            suggest_auto: s.bool("editor.suggestOnTriggerCharacters"),
            suggest_delay: s.int("editor.quickSuggestionsDelay") as f64 / 1000.0,
            max_suggest: s.int("editor.suggest.maxVisibleSuggestions") as usize,
            scroll_beyond: s.bool("editor.scrollBeyondLastLine"),
            auto_import: s.bool("java.completion.autoImport"),
            pad_left: 0.0,
            smooth_caret: if s.bool("editor.smoothCaret") && s.str("workbench.animations") != "off" { 0.07 } else { 0.0 },
        }
    }
    pub fn unit(&self) -> String {
        d::indent_unit(self.tab_size, self.insert_spaces)
    }
}

pub struct Env<'a> {
    pub theme: &'a Theme,
    pub style_key: u64,
    pub s: &'a EditorSettings,
    pub jdk: Option<&'a JavaIndex>,
    pub project: &'a [ClassInfo],
    pub commands: Vec<String>,
}

#[derive(Default)]
pub struct Output {
    pub focused: bool,
    pub changed: bool,
    pub goto_definition: Option<(String, usize)>,
    pub status: Option<String>,
}

pub fn editor_id(doc: &Document) -> Id {
    Id::new(("kav-editor", doc.id))
}

fn sel_of(ctx: &egui::Context, id: Id, doc: &Document) -> (usize, usize) {
    TextEditState::load(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .map(|r| (r.secondary.index, r.primary.index))
        .unwrap_or(doc.sel)
}

fn set_sel(ctx: &egui::Context, id: Id, a: usize, b: usize) {
    let mut st = TextEditState::load(ctx, id).unwrap_or_default();
    st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
    st.store(ctx, id);
}

fn apply_edit(doc: &mut Document, e: d::Edit, ctx: &egui::Context, id: Id, now: f64) {
    if e.text != doc.text {
        doc.text = e.text;
        doc.mark_changed(now);
    }
    set_sel(ctx, id, e.sel.0, e.sel.1);
    doc.sel = (e.sel.0, e.sel.1);
    doc.reveal = Some(false);
}

/// Run an editor command on the document (from keybindings or menus).
pub fn run_command(doc: &mut Document, cmd: &str, ctx: &egui::Context, s: &EditorSettings) -> bool {
    let id = editor_id(doc);
    let now = ctx.input(|i| i.time);
    let sel = sel_of(ctx, id, doc);
    let unit = s.unit();
    let lang = doc.lang;
    let edit = match cmd {
        "editor.action.commentLine" => d::toggle_comment(&doc.text, sel, lang),
        "editor.action.blockComment" => d::block_comment(&doc.text, sel, lang),
        "editor.action.copyLinesDownAction" => Some(d::copy_lines(&doc.text, sel, true)),
        "editor.action.copyLinesUpAction" => Some(d::copy_lines(&doc.text, sel, false)),
        "editor.action.moveLinesDownAction" => d::move_lines(&doc.text, sel, true),
        "editor.action.moveLinesUpAction" => d::move_lines(&doc.text, sel, false),
        "editor.action.deleteLines" => Some(d::delete_lines(&doc.text, sel)),
        "editor.action.insertLineAfter" => Some(d::insert_line(&doc.text, sel, true)),
        "editor.action.insertLineBefore" => Some(d::insert_line(&doc.text, sel, false)),
        "editor.action.indentLines" => Some(d::indent_lines(&doc.text, sel, &unit, s.tab_size, false)),
        "editor.action.outdentLines" => Some(d::indent_lines(&doc.text, sel, &unit, s.tab_size, true)),
        "editor.action.transformToUppercase" => d::transform_case(&doc.text, sel, true),
        "editor.action.transformToLowercase" => d::transform_case(&doc.text, sel, false),
        "editor.action.trimTrailingWhitespace" => Some(d::trim_trailing(&doc.text, sel)),
        "editor.action.formatDocument" => {
            if lang.c_like_braces && lang.mode == highlight::Mode::Code || lang.mode == highlight::Mode::Json || lang.mode == highlight::Mode::Css {
                let t = d::format_braces(&doc.text, lang, &unit);
                let (l, c) = doc.line_col(sel.0);
                let mut nd = d::Edit { text: t, sel: (0, 0) };
                // keep cursor on the same line
                let mut line = 0;
                let mut idx = 0;
                for (i, ch) in nd.text.chars().enumerate() {
                    if line == l {
                        idx = i;
                        break;
                    }
                    if ch == '\n' {
                        line += 1;
                        idx = i + 1;
                    }
                }
                let _ = c;
                nd.sel = (idx, idx);
                Some(nd)
            } else {
                None
            }
        }
        "editor.action.jumpToBracket" => {
            if let Some((_, other)) = d::match_bracket(&doc.text, sel.1, &doc.hl.spans) {
                doc.select(other + 1, other + 1, false);
            }
            None
        }
        "editor.action.addSelectionToNextFindMatch" => {
            let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
            if a == b {
                if let Some((s0, e0, _)) = d::word_at(&doc.text, a) {
                    doc.select(s0, e0, false);
                }
            } else {
                let cs: Vec<char> = doc.text.chars().collect();
                let needle: Vec<char> = cs[a..b].to_vec();
                let n = needle.len();
                let mut found = None;
                for i in b..cs.len().saturating_sub(n - 1) {
                    if cs[i..i + n] == needle[..] {
                        found = Some(i);
                        break;
                    }
                }
                if found.is_none() {
                    for i in 0..a {
                        if i + n <= cs.len() && cs[i..i + n] == needle[..] {
                            found = Some(i);
                            break;
                        }
                    }
                }
                if let Some(i) = found {
                    doc.select(i, i + n, false);
                }
            }
            None
        }
        "undo" | "redo" => {
            doc.undo(cmd == "redo");
            return true;
        }
        "editor.action.triggerSuggest" => {
            doc.completion = Some(CompState { items: Vec::new(), selected: 0, start: sel.1, scroll: 0, visible_from: -1.0 });
            None
        }
        "actions.find" | "editor.action.startFindReplaceAction" => {
            doc.find.open = true;
            doc.find.focus_query = true;
            if cmd == "editor.action.startFindReplaceAction" {
                doc.find.replace_open = true;
            }
            let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
            if a != b {
                let t: String = doc.text.chars().skip(a).take(b - a).collect();
                if !t.contains('\n') {
                    doc.find.query = t;
                }
            } else if doc.find.query.is_empty() {
                if let Some((_, _, w)) = d::word_at(&doc.text, a) {
                    doc.find.query = w;
                }
            }
            doc.find.key = 0;
            None
        }
        "editor.action.nextMatchFindAction" | "editor.action.previousMatchFindAction" => {
            if doc.find.query.is_empty() {
                if let Some((_, _, w)) = d::word_at(&doc.text, sel.1) {
                    doc.find.query = w;
                    doc.find.key = 0;
                }
            }
            update_matches(doc);
            step_match(doc, cmd == "editor.action.nextMatchFindAction", sel.1);
            None
        }
        _ => return false,
    };
    if let Some(e) = edit {
        apply_edit(doc, e, ctx, id, now);
    }
    doc.focus = true;
    true
}

// ------------------------------------------------------------------ find

pub fn update_matches(doc: &mut Document) {
    let f = &mut doc.find;
    let key = d::hash_str(&format!("{}|{}|{}|{}|{}", doc.rev, f.query, f.case, f.word, f.regex));
    if key == f.key {
        return;
    }
    f.key = key;
    f.matches.clear();
    f.error = false;
    if f.query.is_empty() {
        return;
    }
    let mut pat = if f.regex { f.query.clone() } else { regex::escape(&f.query) };
    if f.word {
        pat = format!(r"\b{pat}\b");
    }
    let re = match regex::RegexBuilder::new(&pat).case_insensitive(!f.case).multi_line(true).build() {
        Ok(r) => r,
        Err(_) => {
            f.error = true;
            return;
        }
    };
    // byte -> char conversion with a moving pointer
    let text = &doc.text;
    let mut ci = 0usize;
    let mut bi = 0usize;
    let mut chars = text.char_indices().peekable();
    let mut to_char = |b: usize| -> usize {
        while bi < b {
            match chars.next() {
                Some((_, c)) => {
                    bi += c.len_utf8();
                    ci += 1;
                }
                None => break,
            }
        }
        ci
    };
    for m in re.find_iter(text).take(20000) {
        if m.start() == m.end() {
            continue;
        }
        let s = to_char(m.start());
        let e = to_char(m.end());
        f.matches.push((s, e));
    }
}

fn step_match(doc: &mut Document, forward: bool, from: usize) {
    let n = doc.find.matches.len();
    if n == 0 {
        return;
    }
    let idx = if forward {
        doc.find.matches.iter().position(|(s, _)| *s >= from).unwrap_or(0)
    } else {
        let sel_start = doc.sel.0.min(doc.sel.1);
        doc.find.matches.iter().rposition(|(s, _)| *s < sel_start).unwrap_or(n - 1)
    };
    doc.find.current = idx;
    let (s, e) = doc.find.matches[idx];
    doc.select(s, e, true);
}

fn replace_current(doc: &mut Document, ctx: &egui::Context) {
    update_matches(doc);
    let sel = (doc.sel.0.min(doc.sel.1), doc.sel.0.max(doc.sel.1));
    if let Some(&(s, e)) = doc.find.matches.iter().find(|m| **m == sel) {
        let rep = expand_replacement(doc, s, e);
        let ed = d::insert(&doc.text, (s, e), &rep);
        let id = editor_id(doc);
        apply_edit(doc, ed, ctx, id, ctx.input(|i| i.time));
        update_matches(doc);
        let from = s + rep.chars().count();
        step_match(doc, true, from);
    } else {
        step_match(doc, true, sel.0);
    }
}

fn expand_replacement(doc: &Document, s: usize, e: usize) -> String {
    if !doc.find.regex {
        return doc.find.replace.clone();
    }
    let m: String = doc.text.chars().skip(s).take(e - s).collect();
    let pat = if doc.find.word { format!(r"\b{}\b", doc.find.query) } else { doc.find.query.clone() };
    match regex::RegexBuilder::new(&pat).case_insensitive(!doc.find.case).build() {
        Ok(re) => re.replace(&m, doc.find.replace.as_str()).to_string(),
        Err(_) => doc.find.replace.clone(),
    }
}

fn replace_all(doc: &mut Document, ctx: &egui::Context) -> usize {
    update_matches(doc);
    let ms = doc.find.matches.clone();
    if ms.is_empty() {
        return 0;
    }
    let cs: Vec<char> = doc.text.chars().collect();
    let mut out = String::with_capacity(doc.text.len());
    let mut last = 0;
    for &(s, e) in &ms {
        out.extend(cs[last..s].iter());
        out.push_str(&expand_replacement(doc, s, e));
        last = e;
    }
    out.extend(cs[last..].iter());
    let n = out.chars().count();
    let id = editor_id(doc);
    let sel = (doc.sel.0.min(n), doc.sel.0.min(n));
    apply_edit(doc, d::Edit { text: out, sel }, ctx, id, ctx.input(|i| i.time));
    ms.len()
}

fn icon_toggle(ui: &mut egui::Ui, on: &mut bool, icon: &str, tip: &str, theme: &Theme) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    if *on {
        ui.painter().rect_filled(rect, 3.0, theme.c("inputOption.activeBackground"));
        ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, theme.c("inputOption.activeBorder")), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 3.0, theme.c("list.hoverBackground"));
    }
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(15.0), theme.c("foreground"));
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    if clicked {
        *on = !*on;
    }
    clicked
}

fn icon_button(ui: &mut egui::Ui, icon: &str, tip: &str, theme: &Theme, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    if resp.hovered() && enabled {
        ui.painter().rect_filled(rect, 3.0, theme.c("list.hoverBackground"));
    }
    let col = if enabled { theme.c("foreground") } else { theme.c("foreground").gamma_multiply(0.4) };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(15.0), col);
    let c = resp.clicked() && enabled;
    resp.on_hover_text(tip);
    c
}

fn find_widget(ui: &mut egui::Ui, doc: &mut Document, area: Rect, theme: &Theme) {
    let w = 440.0f32.min(area.width() - 20.0);
    let h = if doc.find.replace_open { 62.0 } else { 34.0 };
    let rect = Rect::from_min_size(Pos2::new(area.right() - w - 20.0, area.top()), Vec2::new(w, h));
    let painter = ui.painter();
    painter.rect_filled(rect.translate(Vec2::new(0.0, 2.0)), CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, theme.c("widget.shadow"));
    painter.rect_filled(rect, CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, theme.c("editorWidget.background"));
    painter.line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(3.0, theme.c("focusBorder").gamma_multiply(0.6)));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(6.0, 5.0))).layout(egui::Layout::top_down(egui::Align::Min)));
    let ctx = ui.ctx().clone();
    let qid = Id::new(("find-q", doc.id));
    let mut changed = false;
    let mut enter = false;
    let mut shift_enter = false;
    child.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let chevron = if doc.find.replace_open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
        if icon_button(ui, chevron, "Toggle Replace", theme, true) {
            doc.find.replace_open = !doc.find.replace_open;
        }
        let te = egui::TextEdit::singleline(&mut doc.find.query).id(qid).hint_text("Find").desired_width(ui.available_width() - 175.0).margin(egui::Margin::symmetric(4, 2));
        let r = ui.add(te);
        if doc.find.focus_query {
            r.request_focus();
            let n = doc.find.query.chars().count();
            let mut st = TextEditState::load(&ctx, qid).unwrap_or_default();
            st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(n))));
            st.store(&ctx, qid);
            doc.find.focus_query = false;
        }
        if r.changed() {
            changed = true;
        }
        if r.has_focus() || r.lost_focus() {
            let (e, se) = ui.input(|i| (i.key_pressed(Key::Enter) && !i.modifiers.shift, i.key_pressed(Key::Enter) && i.modifiers.shift));
            enter = e;
            shift_enter = se;
            if e || se {
                r.request_focus();
            }
        }
        changed |= icon_toggle(ui, &mut doc.find.case, icons::CASE_SENSITIVE, "Match Case", theme);
        changed |= icon_toggle(ui, &mut doc.find.word, icons::WHOLE_WORD, "Match Whole Word", theme);
        changed |= icon_toggle(ui, &mut doc.find.regex, icons::REGEX, "Use Regular Expression", theme);
        let n = doc.find.matches.len();
        let label = if doc.find.error {
            "Invalid".to_string()
        } else if n == 0 {
            if doc.find.query.is_empty() { "No results".into() } else { "No results".into() }
        } else {
            format!("{} of {}", (doc.find.current + 1).min(n), n)
        };
        ui.add_sized(Vec2::new(62.0, 22.0), egui::Label::new(egui::RichText::new(label).size(11.5).color(if n == 0 && !doc.find.query.is_empty() { theme.c("errorForeground") } else { theme.c("descriptionForeground") })));
        if icon_button(ui, icons::ARROW_UP, "Previous Match (Shift+F3)", theme, n > 0) {
            shift_enter = true;
        }
        if icon_button(ui, icons::ARROW_DOWN, "Next Match (F3)", theme, n > 0) {
            enter = true;
        }
        if icon_button(ui, icons::CLOSE, "Close (Escape)", theme, true) {
            doc.find.open = false;
            doc.focus = true;
        }
    });
    if changed {
        doc.find.key = 0;
        update_matches(doc);
        // jump to the first match from the cursor while typing
        let from = doc.sel.0.min(doc.sel.1);
        if let Some(i) = doc.find.matches.iter().position(|(s, _)| *s >= from).or(if doc.find.matches.is_empty() { None } else { Some(0) }) {
            doc.find.current = i;
            let (s, e) = doc.find.matches[i];
            doc.pending_sel = Some((s, e));
            doc.reveal = Some(true);
        }
    }
    if enter || shift_enter {
        update_matches(doc);
        let sel = (doc.sel.0.min(doc.sel.1), doc.sel.0.max(doc.sel.1));
        step_match(doc, enter, if enter { sel.1 } else { sel.0 });
        doc.focus = false;
    }
    if doc.find.replace_open {
        child.add_space(2.0);
        child.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(24.0);
            ui.add(egui::TextEdit::singleline(&mut doc.find.replace).hint_text("Replace").desired_width(ui.available_width() - 175.0).margin(egui::Margin::symmetric(4, 2)));
            if icon_button(ui, icons::REPLACE, "Replace (Enter)", theme, !doc.find.matches.is_empty()) {
                replace_current(doc, &ctx);
            }
            if icon_button(ui, icons::REPLACE_ALL, "Replace All", theme, !doc.find.matches.is_empty()) {
                replace_all(doc, &ctx);
            }
        });
    }
    // keep keyboard focus out of the editor while typing in the widget
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        doc.find.open = false;
        doc.focus = true;
    }
}

// ------------------------------------------------------------------ main view

fn tok_format(theme: &Theme, tok: Tok, font: &FontId, line_h: f32) -> TextFormat {
    let st = theme.tok(tok);
    TextFormat { font_id: font.clone(), color: st.color, italics: st.italic, line_height: Some(line_h), valign: egui::Align::Center, ..Default::default() }
}

fn build_job(text: &str, spans: &[highlight::Span], theme: &Theme, font: &FontId, line_h: f32, wrap: f32) -> LayoutJob {
    let mut job = LayoutJob { text: text.to_owned(), wrap: TextWrapping { max_width: wrap, ..Default::default() }, ..Default::default() };
    let mut pos = 0usize;
    let text_fmt = tok_format(theme, Tok::Text, font, line_h);
    let mut formats: std::collections::HashMap<Tok, TextFormat> = std::collections::HashMap::new();
    for sp in spans {
        if sp.start > pos {
            job.sections.push(LayoutSection { leading_space: 0.0, byte_range: pos..sp.start, format: text_fmt.clone() });
        }
        if sp.end > sp.start && sp.start >= pos && sp.end <= text.len() {
            let f = formats.entry(sp.tok).or_insert_with(|| tok_format(theme, sp.tok, font, line_h)).clone();
            job.sections.push(LayoutSection { leading_space: 0.0, byte_range: sp.start..sp.end, format: f });
            pos = sp.end;
        }
    }
    if pos < text.len() || job.sections.is_empty() {
        job.sections.push(LayoutSection { leading_space: 0.0, byte_range: pos..text.len(), format: text_fmt });
    }
    job
}

fn squiggle(shapes: &mut Vec<Shape>, x0: f32, x1: f32, y: f32, color: Color32) {
    let mut pts = Vec::new();
    let step = 2.0;
    let mut x = x0;
    let mut up = true;
    while x <= x1 + 0.1 {
        pts.push(Pos2::new(x, if up { y - 1.5 } else { y + 0.5 }));
        x += step;
        up = !up;
    }
    if pts.len() >= 2 {
        shapes.push(Shape::line(pts, Stroke::new(1.0, color)));
    }
}

pub fn show(ui: &mut egui::Ui, doc: &mut Document, env: &mut Env) -> Output {
    let mut out = Output::default();
    let ctx = ui.ctx().clone();
    let theme = env.theme;
    let s = env.s.clone();
    let id = editor_id(doc);
    let now = ctx.input(|i| i.time);
    let font = FontId::new(s.font_size, crate::fonts::editor_family_id());
    let line_h = (s.font_size * s.line_height).round();
    doc.line_h = line_h;
    let char_w = ctx.fonts(|f| f.glyph_width(&font, ' '));
    let unit = s.unit();

    if let Some(msg) = &doc.message {
        ui.centered_and_justified(|ui| {
            ui.label(egui::RichText::new(msg).color(theme.c("descriptionForeground")));
        });
        return out;
    }

    // editor commands from keybindings/menus
    for c in std::mem::take(&mut env.commands) {
        run_command(doc, &c, &ctx, &s);
    }

    let full = ui.available_rect_before_wrap();
    ui.allocate_rect(full, Sense::hover());
    ui.painter().rect_filled(full, 0.0, theme.c("editor.background"));
    let mm_w = if s.minimap { (90.0 * s.minimap_scale.max(1.0)).min(full.width() * 0.25) } else { 0.0 };
    let ruler_w = 12.0;
    let text_rect = Rect::from_min_max(full.min, Pos2::new(full.right() - mm_w - if s.minimap { 0.0 } else { ruler_w }, full.bottom()));

    // ---------------------------------------------------------------- input pre-processing
    let has_focus = ctx.memory(|m| m.has_focus(id));
    let mut sel = sel_of(&ctx, id, doc);
    let mut trigger_completion = false;
    let mut refilter = false;
    let comp_visible = doc.completion.as_ref().map(|c| !c.items.is_empty() && now >= c.visible_from).unwrap_or(false);
    if has_focus {
        let events = ctx.input(|i| i.events.clone());
        let needs_custom_text = events.iter().any(|e| match e {
            egui::Event::Text(t) => s.auto_close && t.chars().any(|c| "()[]{}\"'`".contains(c)),
            egui::Event::Key { key: Key::Enter | Key::Tab, pressed: true, modifiers, .. } => !modifiers.ctrl && !modifiers.alt,
            _ => false,
        });
        let mut consumed = vec![false; events.len()];
        for (ei, ev) in events.iter().enumerate() {
            match ev {
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    let m = *modifiers;
                    let plain = !m.ctrl && !m.alt && !m.shift;
                    if comp_visible && plain {
                        let comp = doc.completion.as_mut().unwrap();
                        let n = comp.items.len();
                        match key {
                            Key::ArrowDown => {
                                comp.selected = (comp.selected + 1) % n;
                                consumed[ei] = true;
                                continue;
                            }
                            Key::ArrowUp => {
                                comp.selected = (comp.selected + n - 1) % n;
                                consumed[ei] = true;
                                continue;
                            }
                            Key::PageDown => {
                                comp.selected = (comp.selected + s.max_suggest).min(n - 1);
                                consumed[ei] = true;
                                continue;
                            }
                            Key::PageUp => {
                                comp.selected = comp.selected.saturating_sub(s.max_suggest);
                                consumed[ei] = true;
                                continue;
                            }
                            Key::Enter | Key::Tab => {
                                accept_completion(doc, &ctx, id, &s, sel, now);
                                sel = doc.sel;
                                consumed[ei] = true;
                                continue;
                            }
                            Key::Escape => {
                                doc.completion = None;
                                consumed[ei] = true;
                                continue;
                            }
                            _ => {}
                        }
                    }
                    if *key == Key::Escape && plain {
                        if doc.completion.is_some() {
                            doc.completion = None;
                            consumed[ei] = true;
                        } else if doc.find.open {
                            doc.find.open = false;
                        }
                        // never let Escape take the focus away from the editor
                        consumed[ei] = true;
                        continue;
                    }
                    if matches!(key, Key::ArrowLeft | Key::ArrowRight) && m.command && !m.alt {
                        // word jumps like VS Code (egui's own word boundaries skip too far)
                        let cs: Vec<char> = doc.text.chars().collect();
                        let i = if *key == Key::ArrowRight { crate::tui::word_right_vsc(&cs, sel.1) } else { crate::tui::word_left_vsc(&cs, sel.1) };
                        let a = if m.shift { sel.0 } else { i };
                        set_sel(&ctx, id, a, i);
                        doc.sel = (a, i);
                        sel = (a, i);
                        doc.reveal = Some(false);
                        consumed[ei] = true;
                        continue;
                    }
                    if matches!(key, Key::ArrowUp | Key::ArrowDown) && m.command && !m.alt {
                        // Ctrl+Up/Down: jump to the next point of interest (start / end of methods, classes);
                        // with Shift the selection grows. Stays put when there is none.
                        let pois = crate::tui::poi_lines(&doc.text, doc.lang.id);
                        let cur_line = doc.text.chars().take(sel.1).filter(|c| *c == '\n').count();
                        let target = if *key == Key::ArrowDown { pois.iter().copied().find(|p| *p > cur_line) } else { pois.iter().rev().copied().find(|p| *p < cur_line) };
                        if let Some(t) = target {
                            let mut i = doc.char_of_line_col(t, 0);
                            let cs: Vec<char> = doc.text.chars().skip(i).take(400).collect();
                            i += cs.iter().take_while(|c| **c == ' ' || **c == '\t').count();
                            let a = if m.shift { sel.0 } else { i };
                            set_sel(&ctx, id, a, i);
                            doc.sel = (a, i);
                            sel = (a, i);
                            doc.reveal = Some(false);
                        }
                        doc.completion = None;
                        consumed[ei] = true;
                        continue;
                    }
                    if *key == Key::Enter && !m.ctrl && !m.alt {
                        let e = if s.auto_indent { d::enter(&doc.text, sel, &unit, doc.lang) } else { d::insert(&doc.text, sel, "\n") };
                        apply_edit(doc, e, &ctx, id, now);
                        sel = doc.sel;
                        doc.completion = None;
                        consumed[ei] = true;
                    } else if *key == Key::Tab && !m.ctrl && !m.alt {
                        let e = d::tab(&doc.text, sel, &unit, s.tab_size, m.shift);
                        apply_edit(doc, e, &ctx, id, now);
                        sel = doc.sel;
                        consumed[ei] = true;
                    } else if *key == Key::Backspace && plain {
                        let e = if s.auto_close { d::backspace_pair(&doc.text, sel) } else { None };
                        if let Some(e) = e.or_else(|| d::backspace_indent(&doc.text, sel, s.tab_size)) {
                            apply_edit(doc, e, &ctx, id, now);
                            sel = doc.sel;
                            consumed[ei] = true;
                        }
                        refilter = true;
                    } else if *key == Key::Backspace || *key == Key::Delete {
                        refilter = true;
                    } else if matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End | Key::PageUp | Key::PageDown) || (matches!(key, Key::ArrowUp | Key::ArrowDown) && !comp_visible) {
                        if !matches!(key, Key::ArrowLeft | Key::ArrowRight) {
                            doc.completion = None;
                        }
                    }
                }
                egui::Event::Text(t) => {
                    for c in t.chars() {
                        if c.is_alphanumeric() || c == '_' || c == '.' || c == '@' || c == ':' || c == '>' {
                            trigger_completion = true;
                        } else {
                            // accept on commit characters like '(' or ';'? VS Code only for some langs: close popup
                            doc.completion = None;
                            trigger_completion = false;
                        }
                    }
                    if needs_custom_text {
                        for c in t.chars() {
                            let e = if s.auto_close { d::type_char(&doc.text, sel, c, doc.lang) } else { None };
                            let e = e.unwrap_or_else(|| d::insert(&doc.text, sel, &c.to_string()));
                            apply_edit(doc, e, &ctx, id, now);
                            sel = doc.sel;
                        }
                        consumed[ei] = true;
                    }
                }
                _ => {}
            }
        }
        if consumed.iter().any(|c| *c) {
            let mut k = 0;
            ctx.input_mut(|i| {
                // events may have been appended meanwhile - only remove the ones we looked at
                let total = consumed.len();
                i.events = i
                    .events
                    .drain(..)
                    .enumerate()
                    .filter(|(idx, _)| {
                        let keep = *idx >= total || !consumed[*idx];
                        k += 1;
                        keep
                    })
                    .map(|(_, e)| e)
                    .collect();
            });
        }
    }

    // pending selection from commands/goto
    if let Some((a, b)) = doc.pending_sel.take() {
        let n = doc.text.chars().count();
        set_sel(&ctx, id, a.min(n), b.min(n));
        sel = (a.min(n), b.min(n));
        if doc.reveal.is_none() {
            doc.reveal = Some(false);
        }
    }
    if doc.focus {
        ctx.memory_mut(|m| m.request_focus(id));
        doc.focus = false;
    }

    // ---------------------------------------------------------------- highlight cache
    let style_key = env.style_key ^ (s.rainbow as u64) << 7;
    let lang = doc.lang;
    doc.ensure_lines(s.tab_size);

    // gutter width
    let line_count = doc.lines_cache.1.len().max(1);
    let digits = (line_count as f32).log10().floor() as usize + 1;
    let num_w = if s.line_numbers > 0 { (digits.max(2) as f32 * char_w + 34.0).round() } else { 18.0 };
    let gutter_w = num_w + s.pad_left.max(0.0).round();

    // ---------------------------------------------------------------- scroll area + text edit
    let mut text_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(egui::Layout::top_down(egui::Align::Min)));
    let mut sa = egui::ScrollArea::both().id_salt(("editor-scroll", doc.id)).auto_shrink([false, false]);
    if let Some(y) = doc.scroll_to.take() {
        sa = sa.vertical_scroll_offset(y.max(0.0));
    }
    if s.word_wrap {
        sa = egui::ScrollArea::vertical().id_salt(("editor-scroll", doc.id)).auto_shrink([false, false]);
        if let Some(y) = doc.scroll_to.take() {
            sa = sa.vertical_scroll_offset(y.max(0.0));
        }
    }
    let view_w = text_rect.width() - gutter_w;
    let hl_key_base = style_key;
    let hl = &mut doc.hl;
    let gcache = &mut doc.galley_cache;
    let text_ref = &mut doc.text;
    let wrap_w = if s.word_wrap { (view_w - 16.0).max(50.0) } else { f32::INFINITY };
    let mut layouter = |ui: &egui::Ui, text: &str, _w: f32| -> Arc<egui::Galley> {
        let h = d::hash_str(text);
        let key = h ^ hl_key_base.rotate_left(17) ^ (wrap_w.to_bits() as u64).rotate_left(5) ^ (ui.ctx().pixels_per_point().to_bits() as u64).rotate_left(29) ^ (font.size.to_bits() as u64).rotate_left(41);
        if let Some((k, g)) = gcache.as_ref() {
            if *k == key {
                return g.clone();
            }
        }
        let hk = h ^ hl_key_base;
        if hl.key != hk {
            hl.spans = Arc::new(highlight::highlight(text, lang, s.rainbow));
            hl.key = hk;
        }
        let job = build_job(text, &hl.spans, theme, &font, line_h, wrap_w);
        let g = ui.fonts(|f| f.layout_job(job));
        *gcache = Some((key, g.clone()));
        g
    };

    let view_h = text_rect.height();
    let saout = sa.show(&mut text_ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let bg_idx = ui.painter().add(Shape::Noop);
        let inner = ui.horizontal_top(|ui| {
            ui.add_space(gutter_w);
            ui.scope(|ui| {
                ui.visuals_mut().text_cursor.stroke.color = Color32::TRANSPARENT;
                ui.visuals_mut().selection.bg_fill = theme.c("editor.selectionBackground");
                ui.visuals_mut().selection.stroke = Stroke::NONE;
                let rows = ((view_h / line_h) as usize).max(1);
                egui::TextEdit::multiline(text_ref)
                    .id(id)
                    .font(font.clone())
                    .frame(false)
                    .margin(egui::Margin { left: 2, right: 8, top: 0, bottom: 0 })
                    .desired_width(if s.word_wrap { view_w - 16.0 } else { view_w.max(100.0) })
                    .desired_rows(rows)
                    .lock_focus(true)
                    .layouter(&mut layouter)
                    .show(ui)
            })
            .inner
        });
        let te = inner.inner;
        // scroll beyond last line + click below text
        let extra = if s.scroll_beyond { (view_h - line_h * 3.0).max(0.0) } else { 0.0 };
        let (below, below_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(1.0), extra.max(1.0)), Sense::click());
        let _ = below;
        if below_resp.clicked() {
            let n = text_ref.chars().count();
            set_sel(ui.ctx(), id, n, n);
            ui.memory_mut(|m| m.request_focus(id));
        }
        (te, bg_idx, ui.clip_rect())
    });
    let (te, bg_idx, clip) = saout.inner;
    doc.scroll_y = saout.state.offset.y;
    doc.view_h = saout.inner_rect.height();
    doc.content_h = saout.content_size.y;

    let resp = &te.response;
    out.focused = resp.has_focus();
    if out.focused {
        // keep the focus on Escape (egui would drop it at the start of the next frame)
        ctx.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
    }
    if resp.changed() {
        doc.mark_changed(now);
        out.changed = true;
        doc.ensure_lines(s.tab_size);
    }
    if let Some(r) = te.cursor_range {
        sel = (r.secondary.ccursor.index, r.primary.ccursor.index);
    }
    doc.sel = sel;
    let galley = te.galley.clone();
    let gpos = te.galley_pos;

    // ---------------------------------------------------------------- geometry helpers
    let rows = &galley.rows;
    let mut row_start = Vec::with_capacity(rows.len() + 1);
    let mut row_line = Vec::with_capacity(rows.len());
    {
        let mut c = 0usize;
        let mut line = 0usize;
        for r in rows.iter() {
            row_start.push(c);
            row_line.push(line);
            c += r.char_count_including_newline();
            if r.ends_with_newline {
                line += 1;
            }
        }
        row_start.push(c);
    }
    let row_of = |ci: usize| -> usize {
        match row_start.binary_search(&ci) {
            Ok(i) => {
                // ci at row start; if previous row doesn't end with newline and ci==its end, keep i
                i.min(rows.len().saturating_sub(1))
            }
            Err(i) => i.saturating_sub(1).min(rows.len().saturating_sub(1)),
        }
    };
    let pos_x = |row: usize, ci: usize| -> f32 {
        let col = ci.saturating_sub(row_start[row]);
        gpos.x + rows[row].x_offset(col)
    };
    let row_rect = |row: usize| -> Rect { rows[row].rect.translate(gpos.to_vec2()) };
    let visible = |row: usize| -> bool {
        let r = row_rect(row);
        r.bottom() >= clip.top() && r.top() <= clip.bottom()
    };
    // first/last visible rows
    let first_vis = rows.iter().position(|r| r.rect.bottom() + gpos.y >= clip.top()).unwrap_or(0);
    let last_vis = rows.iter().rposition(|r| r.rect.top() + gpos.y <= clip.bottom()).unwrap_or(rows.len().saturating_sub(1));
    let cursor_row = if rows.is_empty() { 0 } else { row_of(sel.1) };
    let cursor_line = row_line.get(cursor_row).copied().unwrap_or(0);

    // ---------------------------------------------------------------- background shapes
    let mut bg: Vec<Shape> = Vec::new();
    let text_left = gpos.x;
    let full_left = clip.left() + gutter_w;
    if s.line_highlight && !rows.is_empty() && sel.0 == sel.1 {
        let mut r0 = cursor_row;
        while r0 > 0 && !rows[r0 - 1].ends_with_newline {
            r0 -= 1;
        }
        let mut r1 = cursor_row;
        while r1 + 1 < rows.len() && !rows[r1].ends_with_newline {
            r1 += 1;
        }
        let rr = Rect::from_min_max(Pos2::new(clip.left(), row_rect(r0).top()), Pos2::new(clip.right(), row_rect(r1).bottom()));
        bg.push(Shape::rect_filled(rr, 0.0, theme.c("editor.lineHighlightBackground")));
        if theme.has("editor.lineHighlightBorder") && theme.c("editor.lineHighlightBorder") != theme.c("editor.lineHighlightBackground") {
            bg.push(Shape::rect_stroke(rr.shrink(0.5), 0.0, Stroke::new(1.0, theme.c("editor.lineHighlightBorder")), egui::StrokeKind::Inside));
        }
    }
    // indent guides
    if s.indent_guides && !rows.is_empty() {
        let indents = &doc.lines_cache.2;
        let step = char_w * s.tab_size as f32;
        let guide = theme.c("editorIndentGuide.background1");
        let active_guide = theme.c("editorIndentGuide.activeBackground1");
        let cur_level = indents.get(cursor_line).copied().unwrap_or(0) as usize / s.tab_size;
        for row in first_vis..=last_vis.min(rows.len() - 1) {
            if row > 0 && !rows[row - 1].ends_with_newline {
                // continuation row of a wrapped line: still draw
            }
            let line = row_line[row];
            let w = indents.get(line).copied().unwrap_or(0) as usize;
            let levels = w / s.tab_size;
            let rr = row_rect(row);
            for l in 0..levels {
                let x = (text_left + 2.0 + l as f32 * step).round() + 0.5;
                let col = if l + 1 == cur_level && line >= cursor_line.saturating_sub(200) { active_guide } else { guide };
                bg.push(Shape::line_segment([Pos2::new(x, rr.top()), Pos2::new(x, rr.bottom())], Stroke::new(1.0, col)));
            }
        }
    }
    // ruler
    if s.ruler > 0 {
        let x = text_left + 2.0 + s.ruler as f32 * char_w;
        bg.push(Shape::line_segment([Pos2::new(x, clip.top()), Pos2::new(x, clip.bottom())], Stroke::new(1.0, theme.c("editorRuler.foreground"))));
    }
    let range_rects = |a: usize, b: usize, out: &mut Vec<Rect>| {
        if rows.is_empty() || a >= b {
            return;
        }
        let ra = row_of(a);
        let rb = row_of(b);
        for row in ra..=rb {
            if row < first_vis || row > last_vis {
                continue;
            }
            let x0 = if row == ra { pos_x(row, a) } else { pos_x(row, row_start[row]) };
            let x1 = if row == rb { pos_x(row, b) } else { pos_x(row, row_start[row] + rows[row].char_count_excluding_newline()) + char_w * 0.5 };
            let rr = row_rect(row);
            out.push(Rect::from_min_max(Pos2::new(x0, rr.top()), Pos2::new(x1.max(x0 + 2.0), rr.bottom())));
        }
    };
    // find matches
    if doc.find.open && !doc.find.query.is_empty() {
        update_matches(doc);
        let vis_a = row_start.get(first_vis).copied().unwrap_or(0);
        let vis_b = row_start.get(last_vis + 1).copied().unwrap_or(usize::MAX);
        let cur = doc.find.matches.get(doc.find.current).copied();
        for &(a, b) in doc.find.matches.iter() {
            if b < vis_a || a > vis_b {
                continue;
            }
            let mut rs = Vec::new();
            range_rects(a, b, &mut rs);
            let col = if Some((a, b)) == cur { theme.c("editor.findMatchBackground") } else { theme.c("editor.findMatchHighlightBackground") };
            for r in rs {
                bg.push(Shape::rect_filled(r, 2.0, col));
            }
        }
    }
    // occurrences of the word under the cursor / selection
    if s.occurrences && !rows.is_empty() {
        let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
        let word: Option<(String, bool)> = if a != b {
            let t: String = doc.text.chars().skip(a).take(b - a).collect();
            if !t.contains('\n') && t.trim().len() > 0 && b - a < 200 { Some((t, false)) } else { None }
        } else {
            d::word_at(&doc.text, a).map(|(_, _, w)| (w, true))
        };
        if let Some((w, whole)) = word {
            let vis_a = row_start.get(first_vis).copied().unwrap_or(0);
            let vis_b = row_start.get(last_vis + 1).copied().unwrap_or(usize::MAX);
            let cs: Vec<char> = doc.text.chars().collect();
            let wc: Vec<char> = w.chars().collect();
            let n = wc.len();
            let is_w = |c: char| c.is_alphanumeric() || c == '_';
            let mut count = 0;
            let mut i = vis_a;
            let end = vis_b.min(cs.len());
            let col = if whole { theme.c("editor.wordHighlightBackground") } else { theme.c("editor.selectionHighlightBackground") };
            while i + n <= end && count < 400 {
                if cs[i..i + n] == wc[..] && (!whole || ((i == 0 || !is_w(cs[i - 1])) && (i + n >= cs.len() || !is_w(cs[i + n])))) {
                    if !(i == a && i + n == b) || whole {
                        let mut rs = Vec::new();
                        range_rects(i, i + n, &mut rs);
                        for r in rs {
                            bg.push(Shape::rect_filled(r, 2.0, col));
                        }
                    }
                    count += 1;
                    i += n;
                } else {
                    i += 1;
                }
            }
            if count <= 1 && whole {
                // a single occurrence is not interesting: remove the last highlights
                let keep = bg.len() - count.min(bg.len());
                bg.truncate(keep);
            }
        }
    }
    // bracket match
    let mut fg_shapes: Vec<Shape> = Vec::new();
    if s.match_brackets && sel.0 == sel.1 && !rows.is_empty() {
        if let Some((x, y)) = d::match_bracket(&doc.text, sel.1, &doc.hl.spans) {
            for p in [x, y] {
                let row = row_of(p);
                if visible(row) {
                    let x0 = pos_x(row, p);
                    let x1 = pos_x(row, p + 1);
                    let rr = row_rect(row);
                    let r = Rect::from_min_max(Pos2::new(x0, rr.top() + 1.0), Pos2::new(x1, rr.bottom() - 1.0));
                    bg.push(Shape::rect_filled(r, 0.0, theme.c("editorBracketMatch.background")));
                    fg_shapes.push(Shape::rect_stroke(r, 0.0, Stroke::new(1.0, theme.c("editorBracketMatch.border")), egui::StrokeKind::Inside));
                }
            }
        }
    }
    // whitespace rendering
    if s.render_ws > 0 && !rows.is_empty() {
        let col = theme.c("editorWhitespace.foreground");
        let cs: Vec<char> = doc.text.chars().collect();
        for row in first_vis..=last_vis.min(rows.len() - 1) {
            let rr = row_rect(row);
            let start = row_start[row];
            let n = rows[row].char_count_excluding_newline();
            let line_chars = &cs[start.min(cs.len())..(start + n).min(cs.len())];
            let first_non = line_chars.iter().position(|c| !c.is_whitespace()).unwrap_or(n);
            let last_non = line_chars.iter().rposition(|c| !c.is_whitespace()).map(|p| p + 1).unwrap_or(0);
            for (k, c) in line_chars.iter().enumerate() {
                if s.render_ws == 1 && k >= first_non && k < last_non {
                    // boundary: only leading/trailing and multiple spaces
                    if !(*c == ' ' && line_chars.get(k + 1) == Some(&' ')) && !(k > 0 && line_chars[k - 1] == ' ' && *c == ' ') {
                        continue;
                    }
                }
                let x0 = gpos.x + rows[row].x_offset(k);
                let x1 = gpos.x + rows[row].x_offset(k + 1);
                if *c == ' ' {
                    fg_shapes.push(Shape::circle_filled(Pos2::new((x0 + x1) / 2.0, rr.center().y), 1.0, col));
                } else if *c == '\t' {
                    fg_shapes.push(Shape::line_segment([Pos2::new(x0 + 2.0, rr.center().y), Pos2::new(x1 - 2.0, rr.center().y)], Stroke::new(1.0, col)));
                }
            }
        }
    }
    // diagnostics squiggles
    let mut hover_msgs: Vec<(Rect, String, Severity)> = Vec::new();
    if !doc.diags.is_empty() && !rows.is_empty() {
        let total = doc.text.chars().count();
        for dg in doc.diags.iter() {
            let (a, mut b) = if dg.start >= 0 {
                (dg.start as usize, dg.end.max(dg.start + 1) as usize)
            } else {
                let i = doc.char_of_line_col(dg.line.saturating_sub(1), dg.col.saturating_sub(1));
                (i, i + 1)
            };
            if a >= total {
                continue;
            }
            b = b.min(total).max(a + 1);
            let col = if dg.severity == Severity::Error { theme.c("editorError.foreground") } else { theme.c("editorWarning.foreground") };
            let mut rs = Vec::new();
            range_rects(a, b, &mut rs);
            for r in rs {
                squiggle(&mut fg_shapes, r.left(), r.right().max(r.left() + char_w), r.bottom() - 1.5, col);
                hover_msgs.push((r, dg.message.clone(), dg.severity));
            }
        }
    }
    ui.painter().set(bg_idx, Shape::Vec(bg));

    // ---------------------------------------------------------------- cursor
    let painter = ui.painter_at(text_rect);
    if out.focused && !rows.is_empty() {
        let blink_on = !s.blink || ((now - doc.last_edit.max(ctx.input(|i| i.time) - 1000.0)) * 1.0).rem_euclid(1.1) < 0.65 || ctx.input(|i| i.time - i.time.floor()) < 0.0;
        let since = ctx.input(|i| i.time) - ctx.data(|dd| dd.get_temp::<f64>(Id::new("kav-last-key")).unwrap_or(0.0));
        let on = !s.blink || since < 0.6 || (since * 1.0).rem_euclid(1.1) < 0.6;
        let _ = blink_on;
        let crect = galley.pos_from_ccursor(CCursor::new(sel.1)).translate(gpos.to_vec2());
        // smooth caret: glide the painted caret towards its real position
        let crect = if s.smooth_caret > 0.0 {
            let id = ui.id().with("kav-caret");
            let x = ctx.animate_value_with_time(id.with("x"), crect.min.x, s.smooth_caret);
            let y = ctx.animate_value_with_time(id.with("y"), crect.min.y, s.smooth_caret);
            // big jumps (page down, goto line) snap instead of sliding across the screen
            if (y - crect.min.y).abs() > line_h * 6.0 {
                ctx.animate_value_with_time(id.with("x"), crect.min.x, 0.0);
                ctx.animate_value_with_time(id.with("y"), crect.min.y, 0.0);
                crect
            } else {
                Rect::from_min_size(Pos2::new(x, y), crect.size())
            }
        } else {
            crect
        };
        let cc = theme.c("editorCursor.foreground");
        if on {
            let r = match s.cursor_style {
                1 => Rect::from_min_size(crect.min, Vec2::new(char_w, line_h)),
                2 => Rect::from_min_size(Pos2::new(crect.min.x, crect.max.y - 2.0), Vec2::new(char_w, 2.0)),
                _ => Rect::from_min_size(Pos2::new(crect.min.x - 1.0, crect.min.y), Vec2::new(2.0, crect.height().max(line_h))),
            };
            let col = if s.cursor_style == 1 { cc.gamma_multiply(0.6) } else { cc };
            painter.rect_filled(r, 0.0, col);
        }
        if s.blink {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        if let Some(center) = doc.reveal.take() {
            let target = crect.expand2(Vec2::new(char_w * 4.0, line_h * 2.0));
            if center {
                let mid = (crect.center().y - gpos.y) - view_h / 2.0;
                doc.scroll_to = Some(mid.max(0.0));
                ctx.request_repaint();
            } else {
                ui.scroll_to_rect(target, None);
            }
        }
    } else if let Some(center) = doc.reveal.take() {
        if center && !rows.is_empty() {
            let crect = galley.pos_from_ccursor(CCursor::new(sel.1));
            doc.scroll_to = Some((crect.center().y - view_h / 2.0).max(0.0));
            ctx.request_repaint();
        }
    }
    for sh in fg_shapes {
        painter.add(sh);
    }

    // ---------------------------------------------------------------- gutter
    let gutter = Rect::from_min_max(text_rect.min, Pos2::new(text_rect.left() + gutter_w, text_rect.bottom()));
    painter.rect_filled(gutter, 0.0, theme.c("editorGutter.background"));
    if s.line_numbers > 0 && !rows.is_empty() {
        let num_font = FontId::new((s.font_size - 1.0).max(8.0), FontFamily::Monospace);
        let fg = theme.c("editorLineNumber.foreground");
        let afg = theme.c("editorLineNumber.activeForeground");
        let err_lines: std::collections::HashMap<usize, Severity> = doc
            .diags
            .iter()
            .map(|dg| (dg.line.saturating_sub(1), dg.severity))
            .fold(std::collections::HashMap::new(), |mut m, (l, sv)| {
                let e = m.entry(l).or_insert(sv);
                if sv == Severity::Error {
                    *e = sv;
                }
                m
            });
        for row in first_vis..=last_vis.min(rows.len() - 1) {
            if row > 0 && !rows[row - 1].ends_with_newline {
                continue;
            }
            let line = row_line[row];
            let rr = row_rect(row);
            let label = if s.line_numbers == 2 && line != cursor_line {
                (line as i64 - cursor_line as i64).unsigned_abs().to_string()
            } else {
                (line + 1).to_string()
            };
            let col = if line == cursor_line { afg } else { fg };
            painter.text(Pos2::new(gutter.left() + num_w - 22.0, rr.center().y), Align2::RIGHT_CENTER, label, num_font.clone(), col);
            if let Some(sv) = err_lines.get(&line) {
                let c = if *sv == Severity::Error { theme.c("editorError.foreground") } else { theme.c("editorWarning.foreground") };
                painter.text(Pos2::new(gutter.left() + num_w - 10.0, rr.center().y), Align2::CENTER_CENTER, if *sv == Severity::Error { icons::ERROR } else { icons::WARNING }, FontId::proportional(s.font_size * 0.8), c);
            }
        }
    }
    // gutter click selects the line
    let gutter_resp = ui.interact(gutter, Id::new(("gutter", doc.id)), Sense::click_and_drag());
    if gutter_resp.clicked() || gutter_resp.drag_started() {
        if let Some(p) = gutter_resp.interact_pointer_pos() {
            if let Some(row) = rows.iter().position(|r| r.rect.translate(gpos.to_vec2()).bottom() >= p.y) {
                let line = row_line[row];
                let a = row_start[rows.iter().position(|_| true).map(|_| {
                    let mut r0 = row;
                    while r0 > 0 && !rows[r0 - 1].ends_with_newline {
                        r0 -= 1;
                    }
                    r0
                }).unwrap_or(row)];
                let mut r1 = row;
                while r1 + 1 < rows.len() && !rows[r1].ends_with_newline {
                    r1 += 1;
                }
                let b = row_start[r1 + 1].min(doc.text.chars().count());
                let _ = line;
                set_sel(&ctx, id, a, b);
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }
    }
    let _ = full_left;

    // ---------------------------------------------------------------- diagnostic hover
    if let Some(p) = ctx.pointer_hover_pos() {
        if text_rect.contains(p) {
            if let Some((_, msg, sv)) = hover_msgs.iter().find(|(r, _, _)| r.expand2(Vec2::new(0.0, 2.0)).contains(p)) {
                let msg = msg.clone();
                let sv = *sv;
                resp.clone().on_hover_ui_at_pointer(|ui| {
                    ui.set_max_width(520.0);
                    let (ic, col) = if sv == Severity::Error { (icons::ERROR, theme.c("editorError.foreground")) } else { (icons::WARNING, theme.c("editorWarning.foreground")) };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(ic).color(col));
                        ui.label(egui::RichText::new(msg).font(FontId::monospace(12.5)));
                    });
                });
            }
        }
    }

    // ---------------------------------------------------------------- ctrl+click -> definition
    if resp.clicked() && ctx.input(|i| i.modifiers.command) {
        if let Some((_, _, w)) = d::word_at(&doc.text, sel.1) {
            out.goto_definition = Some((w, sel.1));
        }
    }
    if resp.hovered() && ctx.input(|i| i.modifiers.command) {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // ---------------------------------------------------------------- completion
    if trigger_completion && s.suggest_auto && out.focused {
        let open_now = doc.completion.as_ref().map(|c| !c.items.is_empty()).unwrap_or(false);
        compute_completion(doc, env, sel.1, false);
        if let Some(c) = doc.completion.as_mut() {
            if !open_now {
                c.visible_from = now + s.suggest_delay;
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(s.suggest_delay + 0.01));
            }
        }
    } else if (refilter || out.changed) && doc.completion.is_some() {
        let start = doc.completion.as_ref().map(|c| c.start).unwrap_or(0);
        if sel.1 < start || sel.1 == 0 {
            doc.completion = None;
        } else {
            compute_completion(doc, env, sel.1, false);
        }
    } else if let Some(c) = doc.completion.as_ref() {
        if c.items.is_empty() && c.visible_from < 0.0 {
            // explicit trigger (Ctrl+Space)
            compute_completion(doc, env, sel.1, true);
            if let Some(c) = doc.completion.as_mut() {
                c.visible_from = 0.0;
            }
        }
    }
    if !out.focused && !ctx.memory(|m| m.has_focus(id)) {
        if doc.completion.is_some() && !ctx.input(|i| i.pointer.any_down()) {
            doc.completion = None;
        }
    }
    if let Some(comp) = doc.completion.as_ref() {
        if !comp.items.is_empty() && now >= comp.visible_from && !rows.is_empty() {
            let crect = galley.pos_from_ccursor(CCursor::new(comp.start)).translate(gpos.to_vec2());
            if let Some(i) = completion_popup(ui, doc, theme, &s, crect, line_h) {
                if let Some(c) = doc.completion.as_mut() {
                    c.selected = i;
                }
                accept_completion(doc, &ctx, id, &s, sel, now);
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }
    }

    // ---------------------------------------------------------------- minimap + overview ruler
    let mm_rect = Rect::from_min_max(Pos2::new(text_rect.right(), full.top()), full.max);
    if s.minimap {
        minimap(ui, doc, theme, mm_rect, &s, view_h, line_h);
    }
    overview_ruler(ui, doc, theme, Rect::from_min_max(Pos2::new(full.right() - ruler_w, full.top()), full.max), line_h, cursor_line);

    // ---------------------------------------------------------------- find widget
    if doc.find.open {
        find_widget(ui, doc, text_rect, theme);
    }

    // status: selection info
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    if a != b {
        out.status = Some(format!("({} selected)", b - a));
    }
    out
}

fn compute_completion(doc: &mut Document, env: &Env, cursor: usize, explicit: bool) {
    let cx = completion::Context { text: &doc.text, cursor, lang: doc.lang, jdk: env.jdk, project: env.project, explicit };
    let r = completion::complete(&cx);
    // don't pop up on pure numbers
    if !explicit && r.prefix.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        doc.completion = None;
        return;
    }
    let is_member = completion::is_member_pos(&doc.text.chars().collect::<Vec<_>>(), r.start);
    if r.items.is_empty() || (!explicit && r.prefix.is_empty() && !is_member && doc.text.chars().nth(r.start.saturating_sub(1)) != Some('@')) {
        doc.completion = None;
        return;
    }
    let prev_vis = doc.completion.as_ref().map(|c| c.visible_from).unwrap_or(0.0);
    doc.completion = Some(CompState { items: r.items, selected: 0, start: r.start, scroll: 0, visible_from: prev_vis.max(0.0) });
}

fn accept_completion(doc: &mut Document, ctx: &egui::Context, id: Id, s: &EditorSettings, sel: (usize, usize), now: f64) {
    let Some(comp) = doc.completion.take() else { return };
    let Some(item) = comp.items.get(comp.selected) else { return };
    let applied = completion::apply(&doc.text, comp.start, sel.1.max(comp.start), item, &s.unit(), s.auto_import || doc.lang.id != "java");
    apply_edit(doc, d::Edit { text: applied.text, sel: (applied.cursor, applied.cursor) }, ctx, id, now);
}

/// Draws the suggestion list; returns the clicked index.
fn completion_popup(ui: &mut egui::Ui, doc: &mut Document, theme: &Theme, s: &EditorSettings, anchor: Rect, line_h: f32) -> Option<usize> {
    let comp = doc.completion.as_mut()?;
    let n = comp.items.len();
    let visible = n.min(s.max_suggest);
    let item_h = (line_h).max(20.0);
    let w = 460.0;
    let h = visible as f32 * item_h + 4.0;
    let screen = ui.ctx().screen_rect();
    let mut pos = Pos2::new(anchor.left() - 24.0, anchor.bottom() + 2.0);
    if pos.y + h > screen.bottom() {
        pos.y = anchor.top() - h - 2.0;
    }
    pos.x = pos.x.min(screen.right() - w - 4.0).max(screen.left());
    if comp.selected < comp.scroll {
        comp.scroll = comp.selected;
    } else if comp.selected >= comp.scroll + visible {
        comp.scroll = comp.selected + 1 - visible;
    }
    let mut clicked = None;
    let font = FontId::new(s.font_size.min(15.0).max(12.0), FontFamily::Monospace);
    let detail_font = FontId::proportional(12.0);
    let hl = theme.c("editorSuggestWidget.highlightForeground");
    let fg = theme.c("editorSuggestWidget.foreground");
    egui::Area::new(Id::new(("completion", doc.id))).order(egui::Order::Foreground).fixed_pos(pos).interactable(true).show(ui.ctx(), |ui| {
        let rect = Rect::from_min_size(pos, Vec2::new(w, h));
        let p = ui.painter().clone();
        p.rect_filled(rect.translate(Vec2::new(0.0, 3.0)), 4.0, theme.c("widget.shadow"));
        p.rect_filled(rect, 4.0, theme.c("editorSuggestWidget.background"));
        p.rect_stroke(rect, 4.0, Stroke::new(1.0, theme.c("editorSuggestWidget.border")), egui::StrokeKind::Inside);
        let (_, resp) = ui.allocate_exact_size(rect.size(), Sense::click());
        // wheel scrolling
        if resp.hovered() {
            let dy = ui.input(|i| i.raw_scroll_delta.y);
            if dy != 0.0 {
                let steps = (-dy / item_h).round() as i64;
                comp.scroll = (comp.scroll as i64 + steps).clamp(0, (n - visible) as i64) as usize;
                comp.selected = comp.selected.clamp(comp.scroll, comp.scroll + visible - 1);
            }
        }
        for k in 0..visible {
            let i = comp.scroll + k;
            let Some(it) = comp.items.get(i) else { break };
            let r = Rect::from_min_size(Pos2::new(rect.left() + 2.0, rect.top() + 2.0 + k as f32 * item_h), Vec2::new(w - 4.0, item_h));
            let hovered = ui.rect_contains_pointer(r);
            if i == comp.selected {
                p.rect_filled(r, 3.0, theme.c("editorSuggestWidget.selectedBackground"));
            } else if hovered {
                p.rect_filled(r, 3.0, theme.c("list.hoverBackground"));
            }
            if hovered && resp.clicked() {
                clicked = Some(i);
            }
            p.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::CENTER_CENTER, it.kind.icon(), FontId::proportional(15.0), it.kind.color());
            // label with highlighted matches
            let mut job = LayoutJob::default();
            for (ci, ch) in it.label.chars().enumerate() {
                let col = if it.matches.contains(&ci) { hl } else { fg };
                job.append(&ch.to_string(), 0.0, TextFormat { font_id: font.clone(), color: col, ..Default::default() });
            }
            let g = ui.fonts(|f| f.layout_job(job));
            let label_w = g.size().x;
            p.galley(Pos2::new(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, fg);
            if !it.detail.is_empty() {
                let max_detail = (w - 40.0 - label_w - 16.0).max(40.0);
                let mut det = it.detail.clone();
                while det.chars().count() > 3 && ui.fonts(|f| f.layout_no_wrap(det.clone(), detail_font.clone(), fg).size().x) > max_detail {
                    let k = det.chars().count() - 2;
                    det = det.chars().take(k).collect::<String>();
                    det.push('\u{2026}');
                    det = det.chars().collect();
                    if det.ends_with("\u{2026}\u{2026}") {
                        det.pop();
                    }
                }
                p.text(Pos2::new(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, det, detail_font.clone(), theme.c("descriptionForeground"));
            }
        }
        // scrollbar
        if n > visible {
            let frac = visible as f32 / n as f32;
            let bar_h = (h * frac).max(12.0);
            let y = rect.top() + (h - bar_h) * (comp.scroll as f32 / (n - visible) as f32);
            p.rect_filled(Rect::from_min_size(Pos2::new(rect.right() - 6.0, y), Vec2::new(4.0, bar_h)), 2.0, theme.c("scrollbarSlider.background"));
        }
    });
    clicked
}

fn minimap(ui: &mut egui::Ui, doc: &mut Document, theme: &Theme, rect: Rect, s: &EditorSettings, view_h: f32, line_h: f32) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme.c("minimap.background"));
    let scale = s.minimap_scale.max(1.0);
    let lh = 2.0 * scale;
    let cw = 1.0 * scale;
    let starts = doc.lines_cache.1.clone();
    let n_lines = starts.len().max(1);
    let total_h = n_lines as f32 * lh;
    let content_h = doc.content_h.max(1.0);
    let max_scroll = (content_h - view_h).max(1.0);
    let scroll_frac = (doc.scroll_y / max_scroll).clamp(0.0, 1.0);
    let mm_off = if total_h > rect.height() { scroll_frac * (total_h - rect.height()) } else { 0.0 };
    let first_line = (mm_off / lh).floor() as usize;
    let lines_fit = (rect.height() / lh).ceil() as usize + 1;
    let spans = doc.hl.spans.clone();
    let text = doc.text.as_bytes();
    let mut mesh = egui::Mesh::default();
    let mut si = spans.partition_point(|sp| sp.end <= starts.get(first_line).copied().unwrap_or(0));
    for li in first_line..(first_line + lines_fit).min(n_lines) {
        let ls = starts[li];
        let le = if li + 1 < n_lines { starts[li + 1] - 1 } else { text.len() };
        let y = rect.top() + li as f32 * lh - mm_off;
        let mut col = 0usize;
        let mut b = ls;
        while b < le && col < 140 {
            let c = text[b];
            if c == b' ' {
                col += 1;
                b += 1;
                continue;
            }
            if c == b'\t' {
                col += s.tab_size;
                b += 1;
                continue;
            }
            // run of non-space bytes
            let run_start = b;
            while b < le && text[b] != b' ' && text[b] != b'\t' {
                b += 1;
            }
            while si < spans.len() && spans[si].end <= run_start {
                si += 1;
            }
            let tok = if si < spans.len() && spans[si].start <= run_start { spans[si].tok } else { Tok::Text };
            let color = theme.tok(tok).color.gamma_multiply(0.65);
            let len = (b - run_start).min(140 - col.min(140));
            let x = rect.left() + 6.0 + col as f32 * cw;
            mesh.add_colored_rect(Rect::from_min_size(Pos2::new(x, y), Vec2::new(len as f32 * cw, lh * 0.8)), color);
            col += b - run_start;
        }
    }
    painter.add(Shape::mesh(mesh));
    // slider
    let vis_lines = view_h / line_h;
    let slider_top = rect.top() + (doc.scroll_y / line_h) * lh - mm_off;
    let slider = Rect::from_min_size(Pos2::new(rect.left(), slider_top), Vec2::new(rect.width(), vis_lines * lh));
    let resp = ui.interact(rect, Id::new(("minimap", doc.id)), Sense::click_and_drag());
    let hovered = resp.hovered() || resp.dragged();
    painter.rect_filled(slider, 0.0, if hovered { theme.c("minimapSlider.hoverBackground") } else { theme.c("minimapSlider.background") });
    if resp.dragged() || resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let line = ((p.y - rect.top() + mm_off) / lh).max(0.0);
            doc.scroll_to = Some(((line - vis_lines / 2.0) * line_h).clamp(0.0, max_scroll));
            ui.ctx().request_repaint();
        }
    }
}

fn overview_ruler(ui: &mut egui::Ui, doc: &Document, theme: &Theme, rect: Rect, _line_h: f32, cursor_line: usize) {
    let painter = ui.painter_at(rect);
    let n = doc.lines_cache.1.len().max(1) as f32;
    let y_of = |line: usize| rect.top() + (line as f32 / n) * rect.height();
    painter.line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(1.0, theme.c("editorGroupHeader.tabsBorder").gamma_multiply(0.5)));
    for dg in &doc.diags {
        let col = if dg.severity == Severity::Error { theme.c("editorError.foreground") } else { theme.c("editorWarning.foreground") };
        let y = y_of(dg.line.saturating_sub(1));
        painter.rect_filled(Rect::from_min_size(Pos2::new(rect.left() + 6.0, y), Vec2::new(5.0, 3.0)), 0.0, col);
    }
    if doc.find.open {
        let col = theme.c("editor.findMatchBackground");
        let mut last = -10.0;
        for (a, _) in doc.find.matches.iter().take(2000) {
            // approx line via binary search on line starts (byte) - approximate with chars
            let line = doc.lines_cache.1.partition_point(|&st| st <= *a).saturating_sub(1);
            let y = y_of(line);
            if y - last > 1.5 {
                painter.rect_filled(Rect::from_min_size(Pos2::new(rect.left() + 2.0, y), Vec2::new(4.0, 2.0)), 0.0, col);
                last = y;
            }
        }
    }
    painter.rect_filled(Rect::from_min_size(Pos2::new(rect.left() + 1.0, y_of(cursor_line)), Vec2::new(rect.width() - 2.0, 2.0)), 0.0, theme.c("editorCursor.foreground").gamma_multiply(0.7));
}
