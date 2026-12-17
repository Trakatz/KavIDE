//! File explorer tree (lazy loading, VS Code-like look & behaviour).

use crate::icons;
use crate::theme::Theme;
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Vec2};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub struct Node {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub children: Option<Vec<Node>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EditKind {
    NewFile,
    NewFolder,
    Rename,
}

#[derive(Clone, Debug)]
pub struct InlineEdit {
    pub kind: EditKind,
    /// parent folder for New*, the item itself for Rename
    pub target: PathBuf,
    pub text: String,
    pub focus: bool,
}

pub enum Action {
    Open(PathBuf),
    OpenPreview(PathBuf),
    Created(PathBuf, bool),
    Renamed(PathBuf, PathBuf),
    /// Inline rename confirmed: the app renames (it first ends terminals inside the folder).
    Rename(PathBuf, PathBuf),
    Delete(PathBuf),
    RevealInOs(PathBuf),
    OpenTerminal(PathBuf),
    CopyPath(PathBuf),
    CopyRelPath(PathBuf),
    /// copy (false) or cut (true) files to the file clipboard
    Clip(Vec<PathBuf>, bool),
    /// paste the file clipboard into this folder (or the folder of this file)
    Paste(PathBuf),
    /// copy a file / folder next to itself
    Duplicate(PathBuf),
    NewJavaClass(PathBuf),
    Run(PathBuf),
    /// drag & drop inside the tree: move this item into that folder
    Move(PathBuf, PathBuf),
    /// files dropped in from the OS: copy them into that folder
    Import(Vec<PathBuf>, PathBuf),
    /// Ctrl+Z in the explorer: undo the last move / rename
    UndoMove,
    Error(String),
}

pub struct Explorer {
    pub root: Option<Node>,
    pub expanded: HashSet<PathBuf>,
    pub selected: Option<PathBuf>,
    pub edit: Option<InlineEdit>,
    /// something is in the file clipboard (enables "Paste")
    pub clip_ready: bool,
    /// paths that were cut: drawn faded like in VS Code
    pub cut: Vec<PathBuf>,
    pub exclude: Vec<String>,
    pub folders_first: bool,
    pub focused: bool,
    pub collapsed_root: bool,
    pub open_editors_collapsed: bool,
    pub outline_collapsed: bool,
    /// item being dragged inside the tree
    pub drag: Option<PathBuf>,
    /// moves and renames that Ctrl+Z can take back: (from, to), newest last
    pub undo_moves: Vec<(PathBuf, PathBuf)>,
}

fn load_children(dir: &Path, exclude: &[String], folders_first: bool) -> Vec<Node> {
    let mut v: Vec<Node> = match std::fs::read_dir(dir) {
        Ok(rd) => rd
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if exclude.iter().any(|x| x == &name) {
                    return None;
                }
                let path = e.path();
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false) || path.is_dir();
                Some(Node { path, name, is_dir, children: None })
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    v.sort_by(|a, b| {
        if folders_first && a.is_dir != b.is_dir {
            return b.is_dir.cmp(&a.is_dir);
        }
        natord(&a.name.to_lowercase(), &b.name.to_lowercase())
    });
    v
}

/// Natural sort order (file2 < file10).
fn natord(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ai.peek().filter(|c| c.is_ascii_digit()) {
                    na.push(*c);
                    ai.next();
                }
                let mut nb = String::new();
                while let Some(c) = bi.peek().filter(|c| c.is_ascii_digit()) {
                    nb.push(*c);
                    bi.next();
                }
                let o = na.len().cmp(&nb.len()).then(na.cmp(&nb));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                let o = x.cmp(y);
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
                ai.next();
                bi.next();
            }
        }
    }
}

impl Explorer {
    pub fn new() -> Self {
        Explorer {
            root: None,
            expanded: HashSet::new(),
            selected: None,
            clip_ready: false,
            cut: Vec::new(),
            edit: None,
            exclude: Vec::new(),
            folders_first: true,
            focused: false,
            collapsed_root: false,
            open_editors_collapsed: true,
            outline_collapsed: false,
            drag: None,
            undo_moves: Vec::new(),
        }
    }

    pub fn open(&mut self, root: &Path) {
        let name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| root.display().to_string());
        self.root = Some(Node { path: root.to_path_buf(), name, is_dir: true, children: None });
        self.expanded.insert(root.to_path_buf());
        self.refresh();
    }

    pub fn close(&mut self) {
        self.root = None;
        self.expanded.clear();
        self.selected = None;
    }

    pub fn root_path(&self) -> Option<&Path> {
        self.root.as_ref().map(|r| r.path.as_path())
    }

    /// Reload all expanded folders (keeps expansion state).
    pub fn refresh(&mut self) {
        let ex = self.exclude.clone();
        let ff = self.folders_first;
        let expanded = self.expanded.clone();
        fn rec(n: &mut Node, expanded: &HashSet<PathBuf>, ex: &[String], ff: bool) {
            if n.is_dir && expanded.contains(&n.path) {
                let mut kids = load_children(&n.path, ex, ff);
                for k in kids.iter_mut() {
                    rec(k, expanded, ex, ff);
                }
                n.children = Some(kids);
            } else {
                n.children = None;
            }
        }
        if let Some(r) = self.root.as_mut() {
            rec(r, &expanded, &ex, ff);
        }
    }

    pub fn collapse_all(&mut self) {
        if let Some(r) = self.root_path().map(Path::to_path_buf) {
            self.expanded.clear();
            self.expanded.insert(r);
            self.refresh();
        }
    }

    /// Expand parents so a file becomes visible and select it.
    pub fn reveal(&mut self, path: &Path) {
        let Some(root) = self.root_path().map(Path::to_path_buf) else { return };
        if !path.starts_with(&root) {
            return;
        }
        let mut p = path.parent();
        let mut changed = false;
        while let Some(d) = p {
            if !d.starts_with(&root) {
                break;
            }
            if self.expanded.insert(d.to_path_buf()) {
                changed = true;
            }
            p = d.parent();
        }
        if changed {
            self.refresh();
        }
        self.selected = Some(path.to_path_buf());
    }

    /// Folder in which "New File" creates the file (selected folder or parent of selected file).
    pub fn target_folder(&self) -> Option<PathBuf> {
        let root = self.root_path()?.to_path_buf();
        match &self.selected {
            Some(p) if p.is_dir() => Some(p.clone()),
            Some(p) => p.parent().map(Path::to_path_buf).or(Some(root)),
            None => Some(root),
        }
    }

    pub fn start_new(&mut self, kind: EditKind) {
        if let Some(t) = self.target_folder() {
            self.expanded.insert(t.clone());
            self.refresh();
            self.edit = Some(InlineEdit { kind, target: t, text: String::new(), focus: true });
        }
    }

    pub fn start_rename(&mut self, p: &Path) {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.edit = Some(InlineEdit { kind: EditKind::Rename, target: p.to_path_buf(), text: name, focus: true });
    }

    fn commit_edit(&mut self, actions: &mut Vec<Action>) {
        let Some(e) = self.edit.take() else { return };
        let name = e.text.trim().to_string();
        if name.is_empty() {
            return;
        }
        match e.kind {
            EditKind::NewFile | EditKind::NewFolder => {
                let p = e.target.join(&name);
                if p.exists() {
                    actions.push(Action::Error(format!("A file or folder '{name}' already exists.")));
                    return;
                }
                let r = if e.kind == EditKind::NewFolder {
                    std::fs::create_dir_all(&p)
                } else {
                    if let Some(par) = p.parent() {
                        let _ = std::fs::create_dir_all(par);
                    }
                    std::fs::write(&p, "")
                };
                match r {
                    Ok(_) => {
                        self.refresh();
                        self.selected = Some(p.clone());
                        actions.push(Action::Created(p, e.kind == EditKind::NewFolder));
                    }
                    Err(err) => actions.push(Action::Error(format!("Could not create '{name}': {err}"))),
                }
            }
            EditKind::Rename => {
                let to = e.target.parent().map(|p| p.join(&name)).unwrap_or_else(|| PathBuf::from(&name));
                if to == e.target {
                    return;
                }
                actions.push(Action::Rename(e.target, to));
            }
        }
    }

    /// Flatten visible tree rows.
    fn rows(&self) -> Vec<(usize, &Node)> {
        let mut out = Vec::new();
        fn rec<'a>(n: &'a Node, depth: usize, out: &mut Vec<(usize, &'a Node)>, expanded: &HashSet<PathBuf>) {
            if let Some(kids) = &n.children {
                if expanded.contains(&n.path) {
                    for k in kids {
                        out.push((depth, k));
                        rec(k, depth + 1, out, expanded);
                    }
                }
            }
        }
        if let Some(r) = &self.root {
            rec(r, 0, &mut out, &self.expanded);
        }
        out
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, theme: &Theme, indent: f32, guides: bool, open_files: &[PathBuf], active: Option<&Path>, dirty: &[PathBuf]) -> Vec<Action> {
        if self.edit.is_none() && ui.ctx().memory(|m| m.focused().is_some()) {
            self.focused = false;
        }
        let mut actions = Vec::new();
        let row_h = (ui.text_style_height(&egui::TextStyle::Body) + 9.0).round();
        let font = egui::TextStyle::Body.resolve(ui.style());
        let rows: Vec<(usize, PathBuf, String, bool, bool)> = self
            .rows()
            .into_iter()
            .map(|(d, n)| (d, n.path.clone(), n.name.clone(), n.is_dir, self.expanded.contains(&n.path)))
            .collect();
        let mut toggle: Option<PathBuf> = None;
        // row under the mouse: Ctrl+C / X / V act on it even without a click
        let mut hover_row: Option<PathBuf> = None;
        let width = ui.available_width();
        let list_hover = theme.c("list.hoverBackground");
        let sel_bg = if self.focused { theme.c("list.activeSelectionBackground") } else { theme.c("list.inactiveSelectionBackground") };
        let fg = theme.c("sideBar.foreground");
        let guide_col = theme.c("tree.indentGuidesStroke");
        // ---- drag & drop: inside the tree, or files from the OS
        let ext_hover = ui.input(|i| !i.raw.hovered_files.is_empty());
        let dropped: Vec<PathBuf> = ui.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        let ext = ext_hover || !dropped.is_empty();
        if ext {
            ui.ctx().request_repaint();
        }
        let ptr = if ext { crate::paths::os_cursor(ui.ctx()) } else { ui.input(|i| i.pointer.latest_pos()) };
        let dnd = self.drag.is_some() || ext;
        let mut drop_target: Option<PathBuf> = None;
        let mut row_rects: Vec<(PathBuf, Rect)> = Vec::new();

        // inline "new" row is inserted right after its target folder
        let new_edit_parent = self.edit.as_ref().filter(|e| e.kind != EditKind::Rename).map(|e| e.target.clone());
        let root_path = self.root_path().map(Path::to_path_buf);
        let mut draw_edit_row = |ui: &mut egui::Ui, depth: usize, this: &mut Explorer, actions: &mut Vec<Action>| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::hover());
            let x = rect.left() + 8.0 + depth as f32 * indent + 16.0;
            let is_folder = this.edit.as_ref().map(|e| e.kind == EditKind::NewFolder).unwrap_or(false);
            let (ic, col) = if is_folder { (icons::FOLDER, fg) } else { icons::file_icon(&this.edit.as_ref().map(|e| e.text.clone()).unwrap_or_default()) };
            ui.painter().text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, ic, FontId::new(font.size + 2.0, egui::FontFamily::Proportional), col);
            let edit_rect = Rect::from_min_max(Pos2::new(x + 22.0, rect.top() + 1.0), Pos2::new(rect.right() - 4.0, rect.bottom() - 1.0));
            this.edit_widget(ui, edit_rect, actions);
        };
        if new_edit_parent.is_some() && new_edit_parent == root_path {
            draw_edit_row(ui, 0, self, &mut actions);
        }

        for (depth, path, name, is_dir, expanded) in rows {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click_and_drag());
            if resp.drag_started_by(egui::PointerButton::Primary) && self.edit.is_none() {
                self.drag = Some(path.clone());
                self.selected = Some(path.clone());
                self.focused = true;
            }
            if dnd && ptr.map(|p| rect.contains(p)).unwrap_or(false) && ui.clip_rect().contains(ptr.unwrap_or_default()) {
                drop_target = if is_dir { Some(path.clone()) } else { path.parent().map(Path::to_path_buf) };
            }
            row_rects.push((path.clone(), rect));
            let resp = if self.drag.is_none() { resp.on_hover_text_at_pointer(path.display().to_string()) } else { resp };
            if resp.hovered() {
                hover_row = Some(path.clone());
            }
            let selected = self.selected.as_ref() == Some(&path);
            if selected {
                ui.painter().rect_filled(rect, 0.0, sel_bg);
                if self.focused {
                    ui.painter().rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.0, theme.c("list.focusOutline")), egui::StrokeKind::Inside);
                }
            } else if resp.hovered() && self.drag.is_none() {
                ui.painter().rect_filled(rect, 0.0, list_hover);
            }
            if guides {
                for d in 0..depth {
                    let gx = rect.left() + 8.0 + d as f32 * indent + 7.0;
                    ui.painter().line_segment([Pos2::new(gx, rect.top()), Pos2::new(gx, rect.bottom())], Stroke::new(1.0, guide_col.gamma_multiply(0.6)));
                }
            }
            let x = rect.left() + 8.0 + depth as f32 * indent;
            let cy = rect.center().y;
            let icon_font = FontId::new(font.size + 2.0, egui::FontFamily::Proportional);
            if is_dir {
                let chev = if expanded { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
                ui.painter().text(Pos2::new(x, cy), Align2::LEFT_CENTER, chev, icon_font.clone(), fg);
            } else {
                let (ic, col) = icons::file_icon(&name);
                ui.painter().text(Pos2::new(x + 16.0, cy), Align2::LEFT_CENTER, ic, icon_font.clone(), col);
            }
            let text_x = if is_dir { x + 18.0 } else { x + 36.0 };
            let renaming = self.edit.as_ref().map(|e| e.kind == EditKind::Rename && e.target == path).unwrap_or(false);
            if renaming {
                let edit_rect = Rect::from_min_max(Pos2::new(text_x - 2.0, rect.top() + 1.0), Pos2::new(rect.right() - 4.0, rect.bottom() - 1.0));
                self.edit_widget(ui, edit_rect, &mut actions);
            } else {
                let is_dirty = dirty.contains(&path);
                let is_active = active == Some(path.as_path());
                let mut col = if selected && self.focused { theme.c("list.activeSelectionForeground") } else { fg };
                if is_dirty {
                    col = theme.c("editorWarning.foreground").lerp_to_gamma(col, 0.3);
                }
                if self.cut.contains(&path) {
                    col = col.gamma_multiply(0.45);
                }
                let _ = is_active;
                ui.painter().with_clip_rect(rect).text(Pos2::new(text_x, cy), Align2::LEFT_CENTER, &name, font.clone(), col);
                if is_dirty {
                    ui.painter().text(Pos2::new(rect.right() - 12.0, cy), Align2::CENTER_CENTER, "\u{25CF}", FontId::proportional(9.0), col);
                }
                let _ = open_files;
            }
            if resp.clicked() {
                self.selected = Some(path.clone());
                self.focused = true;
                if is_dir {
                    toggle = Some(path.clone());
                } else {
                    actions.push(Action::OpenPreview(path.clone()));
                }
            }
            if resp.double_clicked() && !is_dir {
                actions.push(Action::Open(path.clone()));
            }
            resp.context_menu(|ui| {
                self.selected = Some(path.clone());
                ui.set_min_width(220.0);
                if is_dir {
                    if ui.button("New File...").clicked() {
                        self.start_new(EditKind::NewFile);
                        ui.close_menu();
                    }
                    if ui.button("New Folder...").clicked() {
                        self.start_new(EditKind::NewFolder);
                        ui.close_menu();
                    }
                    if ui.button("New Java Class...").clicked() {
                        actions.push(Action::NewJavaClass(path.clone()));
                        ui.close_menu();
                    }
                    if ui.button("Open in Integrated Terminal").clicked() {
                        actions.push(Action::OpenTerminal(path.clone()));
                        ui.close_menu();
                    }
                    ui.separator();
                } else {
                    if ui.button("Open").clicked() {
                        actions.push(Action::Open(path.clone()));
                        ui.close_menu();
                    }
                    if ui.button("Run File").clicked() {
                        actions.push(Action::Run(path.clone()));
                        ui.close_menu();
                    }
                    ui.separator();
                }
                if ui.button("Reveal in File Explorer").clicked() {
                    actions.push(Action::RevealInOs(path.clone()));
                    ui.close_menu();
                }
                ui.separator();
                if ui.add(egui::Button::new("Cut").shortcut_text("Ctrl+X")).clicked() {
                    actions.push(Action::Clip(vec![path.clone()], true));
                    ui.close_menu();
                }
                if ui.add(egui::Button::new("Copy").shortcut_text("Ctrl+C")).clicked() {
                    actions.push(Action::Clip(vec![path.clone()], false));
                    ui.close_menu();
                }
                if ui.add_enabled(self.clip_ready, egui::Button::new("Paste").shortcut_text("Ctrl+V")).clicked() {
                    actions.push(Action::Paste(path.clone()));
                    ui.close_menu();
                }
                if ui.add(egui::Button::new("Duplicate").shortcut_text("Ctrl+D")).clicked() {
                    actions.push(Action::Duplicate(path.clone()));
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Copy Path").clicked() {
                    actions.push(Action::CopyPath(path.clone()));
                    ui.close_menu();
                }
                if ui.button("Copy Relative Path").clicked() {
                    actions.push(Action::CopyRelPath(path.clone()));
                    ui.close_menu();
                }
                ui.separator();
                if ui.add(egui::Button::new("Rename...").shortcut_text("F2")).clicked() {
                    self.start_rename(&path);
                    ui.close_menu();
                }
                if ui.add(egui::Button::new("Delete").shortcut_text("Del")).clicked() {
                    actions.push(Action::Delete(path.clone()));
                    ui.close_menu();
                }
            });
            if is_dir && expanded && new_edit_parent.as_ref() == Some(&path) {
                draw_edit_row(ui, depth + 1, self, &mut actions);
            }
        }
        // empty space: context menu for root + click to deselect
        let rest = ui.available_rect_before_wrap();
        let rest_h = rest.height().max(row_h * 2.0);
        let (r, resp) = ui.allocate_exact_size(Vec2::new(width, rest_h), Sense::click());
        let hover_empty = resp.hovered();
        if dnd && drop_target.is_none() && ptr.map(|p| r.contains(p) && ui.clip_rect().contains(p)).unwrap_or(false) {
            drop_target = root_path.clone();
        }
        // a folder cannot go into itself, and dropping it where it already is does nothing
        if let (Some(src), Some(t)) = (&self.drag, &drop_target) {
            if src.parent() == Some(t.as_path()) || t.starts_with(src) {
                drop_target = None;
            }
        }
        if let Some(t) = &drop_target {
            // highlight the target folder with everything shown inside it
            let all = root_path.as_ref() == Some(t);
            let mut area = if all { r } else { Rect::NOTHING };
            for (p, rr) in &row_rects {
                if all || p.starts_with(t) {
                    area = area.union(*rr);
                }
            }
            if area.is_positive() {
                let accent = theme.c("focusBorder");
                ui.painter().rect_filled(area, 2.0, accent.gamma_multiply(0.14));
                ui.painter().rect_stroke(area.shrink(0.5), 2.0, Stroke::new(1.0, accent), egui::StrokeKind::Inside);
            }
        }
        if let Some(src) = self.drag.clone() {
            if ui.input(|i| i.pointer.any_released() || !i.pointer.any_down()) {
                self.drag = None;
                if let Some(t) = drop_target.clone() {
                    actions.push(Action::Move(src, t));
                }
            } else if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                // the dragged item follows the mouse
                ui.ctx().set_cursor_icon(if drop_target.is_some() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::NoDrop });
                let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("explorer-drag")));
                let (ic, col) = if src.is_dir() { (icons::FOLDER, fg) } else { icons::file_icon(&name) };
                let g = painter.layout_no_wrap(name, font.clone(), fg);
                let at = p + Vec2::new(14.0, 8.0);
                let bx = Rect::from_min_size(at, Vec2::new(g.size().x + 34.0, row_h));
                painter.rect_filled(bx, 4.0, theme.c("list.activeSelectionBackground").gamma_multiply(0.92));
                painter.text(Pos2::new(bx.left() + 8.0, bx.center().y), Align2::LEFT_CENTER, ic, FontId::new(font.size + 2.0, egui::FontFamily::Proportional), col);
                painter.galley(Pos2::new(bx.left() + 26.0, bx.center().y - g.size().y / 2.0), g, fg);
            }
        }
        if !dropped.is_empty() {
            if let Some(t) = drop_target.clone() {
                // dropped onto the explorer: copy into the folder (the app opens files dropped elsewhere)
                ui.ctx().input_mut(|i| i.raw.dropped_files.clear());
                actions.push(Action::Import(dropped, t));
            }
        }
        let _ = r;
        if resp.clicked() {
            self.selected = None;
            self.focused = true;
        }
        resp.context_menu(|ui| {
            self.selected = None;
            if ui.button("New File...").clicked() {
                self.start_new(EditKind::NewFile);
                ui.close_menu();
            }
            if ui.button("New Folder...").clicked() {
                self.start_new(EditKind::NewFolder);
                ui.close_menu();
            }
            if let Some(root) = self.root_path().map(Path::to_path_buf) {
                if ui.add_enabled(self.clip_ready, egui::Button::new("Paste").shortcut_text("Ctrl+V")).clicked() {
                    actions.push(Action::Paste(root.clone()));
                    ui.close_menu();
                }
                if ui.button("New Java Class...").clicked() {
                    actions.push(Action::NewJavaClass(root.clone()));
                    ui.close_menu();
                }
                if ui.button("Open in Integrated Terminal").clicked() {
                    actions.push(Action::OpenTerminal(root.clone()));
                    ui.close_menu();
                }
                if ui.button("Reveal in File Explorer").clicked() {
                    actions.push(Action::RevealInOs(root));
                    ui.close_menu();
                }
            }
        });
        if let Some(t) = toggle {
            if !self.expanded.remove(&t) {
                self.expanded.insert(t);
            }
            self.refresh();
        }
        // Ctrl+C / X / V: on the row under the mouse, else on the selection while the explorer
        // has the keyboard. They arrive as clipboard events, not as keys.
        let hovering = hover_row.is_some() || hover_empty;
        if self.edit.is_none() && (hovering || self.focused) {
            let (copy, cut, paste) = ui.input(|i| {
                (
                    i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
                    i.events.iter().any(|e| matches!(e, egui::Event::Cut)),
                    i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
                )
            });
            let root = self.root_path().map(Path::to_path_buf);
            let src = if hovering { hover_row.clone() } else { self.selected.clone() };
            let mut used = false;
            if copy || cut {
                if let Some(p) = src {
                    if hover_row.is_some() {
                        self.selected = Some(p.clone());
                    }
                    actions.push(Action::Clip(vec![p], cut));
                    used = true;
                }
            }
            if paste && self.clip_ready {
                let target = if hovering { hover_row.clone().or(root) } else { self.selected.clone().or(root) };
                if let Some(t) = target {
                    actions.push(Action::Paste(t));
                    used = true;
                }
            }
            // Del on the row under the mouse (asks first, goes to the recycle bin)
            if let Some(p) = hover_row.clone() {
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)) {
                    self.selected = Some(p.clone());
                    actions.push(Action::Delete(p));
                }
            }
            if used {
                // the editor must not also copy / paste text
                ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_))));
            }
        }
        // other keys while the explorer is focused
        if self.focused && self.edit.is_none() {
            let (f2, del, dup) = ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::F2), i.consume_key(egui::Modifiers::NONE, egui::Key::Delete), i.consume_key(egui::Modifiers::COMMAND, egui::Key::D)));
            if !self.undo_moves.is_empty() && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
                actions.push(Action::UndoMove);
            }
            if let Some(sel) = self.selected.clone() {
                if f2 {
                    self.start_rename(&sel);
                }
                if del {
                    actions.push(Action::Delete(sel.clone()));
                }
                if dup {
                    actions.push(Action::Duplicate(sel));
                }
            }
        }
        actions
    }

    fn edit_widget(&mut self, ui: &mut egui::Ui, rect: Rect, actions: &mut Vec<Action>) {
        let Some(e) = self.edit.as_mut() else { return };
        let id = Id::new("explorer-inline-edit");
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let te = egui::TextEdit::singleline(&mut e.text).id(id).desired_width(rect.width()).margin(egui::Margin::symmetric(4, 1));
        let r = child.add(te);
        if e.focus {
            r.request_focus();
            // select name without extension when renaming
            if e.kind == EditKind::Rename {
                let stem_len = match e.text.rfind('.') {
                    Some(p) if p > 0 => e.text[..p].chars().count(),
                    _ => e.text.chars().count(),
                };
                let mut st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(stem_len))));
                st.store(ui.ctx(), id);
            }
            e.focus = false;
        }
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if esc {
            self.edit = None;
        } else if r.lost_focus() {
            if enter || !e.text.trim().is_empty() {
                self.commit_edit(actions);
            } else {
                self.edit = None;
            }
        }
        let _ = Color32::WHITE;
    }
}
