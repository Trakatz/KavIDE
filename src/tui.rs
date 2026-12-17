//! TUI mode: the whole window becomes a character grid, like nvim or htop.
//!
//! Everything is drawn cell by cell in one monospace font (a Nerd Font if one is installed),
//! all text has the same size, icons are font glyphs. Box drawing characters are drawn exactly
//! on the cell grid (like modern terminals do), so lines connect without gaps.
//!
//! Screens: Home (menu), Files (explorer menu), Edit (nvim-like modal editor).
//! Keys in menus: W/S or arrows move, A/D or left/right go up/into, Space/E/Enter select, Esc back.

use crate::app::*;
use crate::completion;
use crate::document as d;
use crate::editor::EditorSettings;
use crate::icons;
use crate::java::Severity;
use crate::theme::Tok;
use egui::{Align2, Color32, CornerRadius, Event, FontId, Id, Key, Modifiers, Pos2, Rect, Sense, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

// ====================================================================== themes

#[derive(Clone)]
pub struct TuiTheme {
    pub name: &'static str,
    pub bg: Color32,
    pub panel: Color32,
    pub fg: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub sel: Color32,
    pub cursorline: Color32,
    pub border: Color32,
    pub normal: Color32,
    pub insert: Color32,
    pub visual: Color32,
    pub command: Color32,
    pub err: Color32,
    pub warn: Color32,
    pub ok: Color32,
    // syntax: keyword, type, function, string, number, comment, constant, operator
    pub syn: [Color32; 8],
}

fn hex(s: &str) -> Color32 {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

#[allow(clippy::too_many_arguments)]
fn th(name: &'static str, c: [&str; 16], syn: [&str; 8]) -> TuiTheme {
    TuiTheme {
        name,
        bg: hex(c[0]),
        panel: hex(c[1]),
        fg: hex(c[2]),
        dim: hex(c[3]),
        accent: hex(c[4]),
        accent2: hex(c[5]),
        sel: hex(c[6]),
        cursorline: hex(c[7]),
        border: hex(c[8]),
        normal: hex(c[9]),
        insert: hex(c[10]),
        visual: hex(c[11]),
        command: hex(c[12]),
        err: hex(c[13]),
        warn: hex(c[14]),
        ok: hex(c[15]),
        syn: syn.map(hex),
    }
}

pub fn themes() -> Vec<TuiTheme> {
    vec![
        th(
            "Midnight",
            ["#0b1120", "#111a2e", "#c8d3f5", "#5a6a94", "#7aa2ff", "#c099ff", "#233462", "#131d36", "#24304f", "#7aa2ff", "#8bd5a0", "#c099ff", "#ffc777", "#ff6b81", "#ffc777", "#8bd5a0"],
            ["#c099ff", "#65bcff", "#82aaff", "#c3e88d", "#ff966c", "#5f6f9c", "#ffc777", "#89ddff"],
        ),
        th(
            "Ember",
            ["#1a1210", "#241917", "#ead7c3", "#8a7464", "#ff9e64", "#e5c07b", "#4a2e22", "#221816", "#3a2a24", "#ff9e64", "#b5cc7a", "#d3869b", "#e5c07b", "#f2594b", "#e5c07b", "#b5cc7a"],
            ["#f27c5c", "#e5c07b", "#f4b46e", "#b5cc7a", "#d3869b", "#7a6658", "#e0a458", "#f2a97b"],
        ),
        th(
            "Moss",
            ["#07110b", "#0c1a12", "#b8f5c8", "#4f7a5c", "#4ade80", "#a3e635", "#14532d", "#0d1f14", "#1c3a26", "#4ade80", "#a3e635", "#2dd4bf", "#facc15", "#f87171", "#facc15", "#4ade80"],
            ["#86efac", "#5eead4", "#bef264", "#fde68a", "#fca5a5", "#3f6b4c", "#facc15", "#6ee7b7"],
        ),
        th(
            "Amber",
            ["#120c02", "#1a1204", "#ffb000", "#8a5f00", "#ffcc33", "#ffd966", "#4a3300", "#1d1405", "#3a2900", "#ffcc33", "#ffd966", "#ffe08a", "#ffbf40", "#ff7a33", "#ffd966", "#ffcc33"],
            ["#ffcc33", "#ffd966", "#ffe08a", "#e69b00", "#ffbf40", "#7a5200", "#ffd24d", "#ffb84d"],
        ),
        th(
            "Espresso",
            ["#1b1411", "#241a16", "#e8d8c8", "#8f7a6a", "#e0a96d", "#d79fbd", "#4a3326", "#231a16", "#3a2a22", "#e0a96d", "#a8c686", "#d79fbd", "#f2c38b", "#e5604f", "#f2c38b", "#a8c686"],
            ["#e57d5a", "#e0b872", "#f2c38b", "#a8c686", "#d79fbd", "#6e5b4e", "#d79fbd", "#d6a77a"],
        ),
        th(
            "Glacier",
            ["#1e2430", "#242b38", "#d8dee9", "#7b8799", "#88c0d0", "#b48ead", "#3b4a62", "#252d3b", "#34405a", "#88c0d0", "#a3be8c", "#b48ead", "#ebcb8b", "#bf616a", "#ebcb8b", "#a3be8c"],
            ["#81a1c1", "#8fbcbb", "#88c0d0", "#a3be8c", "#b48ead", "#5d6b80", "#d08770", "#81a1c1"],
        ),
        th(
            "Neon",
            ["#16112a", "#1d1636", "#e6defc", "#7f72a8", "#ff4fd8", "#3ef2ff", "#3d2470", "#1f1738", "#3a2c66", "#3ef2ff", "#7dff8a", "#ff4fd8", "#ffd84f", "#ff4f6b", "#ffd84f", "#7dff8a"],
            ["#ff4fd8", "#3ef2ff", "#ffd84f", "#7dff8a", "#ff8f4f", "#6a5d94", "#ff8f4f", "#3ef2ff"],
        ),
        th(
            "Sakura",
            ["#fdf6f8", "#f6e8ee", "#4a3540", "#9c7f8c", "#d6457a", "#7a5bb8", "#f6c6d6", "#faeaf0", "#ead0da", "#d6457a", "#3f8f5a", "#7a5bb8", "#c96a1e", "#c0392b", "#c96a1e", "#3f8f5a"],
            ["#c2356b", "#7a5bb8", "#2f7fb6", "#3f8f5a", "#c96a1e", "#b39aa6", "#c96a1e", "#8a5a70"],
        ),
        th(
            "Paper",
            ["#f6f3ea", "#ebe6d8", "#2b2a26", "#8c877a", "#2f6fdb", "#8b46c9", "#cfdcf5", "#eee9dc", "#d4cdbb", "#2f6fdb", "#2e8b57", "#8b46c9", "#b8860b", "#c0392b", "#b8860b", "#2e8b57"],
            ["#8b46c9", "#1f7a8c", "#2f6fdb", "#2e8b57", "#c2571a", "#9a9484", "#b8860b", "#5a5a5a"],
        ),
    ]
}

/// The theme of the GUI, as a TUI theme ("IDE theme").
fn from_ide(t: &crate::theme::Theme) -> TuiTheme {
    let bg = t.c("editor.background");
    TuiTheme {
        name: "IDE theme",
        bg,
        panel: crate::workbench::shade(bg, 0.06),
        fg: t.c("editor.foreground"),
        dim: t.c("descriptionForeground"),
        accent: t.c("focusBorder"),
        accent2: t.ansi(5),
        sel: t.c("editor.selectionBackground"),
        cursorline: crate::workbench::shade(bg, 0.035),
        border: t.c("panel.border"),
        normal: t.ansi(4),
        insert: t.ansi(2),
        visual: t.ansi(5),
        command: t.ansi(3),
        err: t.c("editorError.foreground"),
        warn: t.c("editorWarning.foreground"),
        ok: t.ansi(2),
        syn: [
            t.tok(Tok::Keyword).color,
            t.tok(Tok::Type).color,
            t.tok(Tok::Function).color,
            t.tok(Tok::String).color,
            t.tok(Tok::Number).color,
            t.tok(Tok::Comment).color,
            t.tok(Tok::Constant).color,
            t.tok(Tok::Operator).color,
        ],
    }
}

fn syn_color(t: &TuiTheme, tok: Tok) -> Color32 {
    match tok {
        Tok::Keyword => t.syn[0],
        Tok::Type | Tok::Tag => t.syn[1],
        Tok::Function | Tok::Property | Tok::Heading => t.syn[2],
        Tok::String | Tok::Escape => t.syn[3],
        Tok::Number => t.syn[4],
        Tok::Comment => t.syn[5],
        Tok::Constant | Tok::Annotation | Tok::Attribute => t.syn[6],
        Tok::Operator | Tok::Bracket1 => t.syn[7],
        Tok::Bracket2 => t.syn[0],
        Tok::Bracket3 => t.syn[1],
        _ => t.fg,
    }
}

// ====================================================================== grid

#[derive(Clone, Copy, PartialEq)]
struct Cell {
    ch: char,
    fg: Color32,
    bg: Color32,
}

struct Grid {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
}

impl Grid {
    fn new(cols: usize, rows: usize, fg: Color32, bg: Color32) -> Grid {
        Grid { cols, rows, cells: vec![Cell { ch: ' ', fg, bg }; cols * rows] }
    }

    fn set(&mut self, x: usize, y: usize, ch: char, fg: Color32, bg: Option<Color32>) {
        if x < self.cols && y < self.rows {
            let c = &mut self.cells[y * self.cols + x];
            c.ch = ch;
            c.fg = fg;
            if let Some(b) = bg {
                c.bg = b;
            }
        }
    }

    fn bg(&mut self, x: usize, y: usize, bg: Color32) {
        if x < self.cols && y < self.rows {
            self.cells[y * self.cols + x].bg = bg;
        }
    }

    /// Write text, clipped at `max_x` (exclusive). Returns the column after the text.
    fn put(&mut self, x: usize, y: usize, s: &str, fg: Color32, bg: Option<Color32>, max_x: usize) -> usize {
        let mut cx = x;
        for ch in s.chars() {
            if cx >= max_x.min(self.cols) {
                break;
            }
            self.set(cx, y, ch, fg, bg);
            cx += 1;
        }
        cx
    }

    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, bg: Color32) {
        for yy in y..(y + h).min(self.rows) {
            for xx in x..(x + w).min(self.cols) {
                let c = &mut self.cells[yy * self.cols + xx];
                c.bg = bg;
                c.ch = ' ';
            }
        }
    }

    /// A rounded box with a title in the top border.
    fn frame(&mut self, x: usize, y: usize, w: usize, h: usize, title: &str, fg: Color32, title_fg: Color32, bg: Color32) {
        if w < 2 || h < 2 {
            return;
        }
        self.fill(x, y, w, h, bg);
        for xx in x + 1..x + w - 1 {
            self.set(xx, y, '─', fg, None);
            self.set(xx, y + h - 1, '─', fg, None);
        }
        for yy in y + 1..y + h - 1 {
            self.set(x, yy, '│', fg, None);
            self.set(x + w - 1, yy, '│', fg, None);
        }
        self.set(x, y, '╭', fg, None);
        self.set(x + w - 1, y, '╮', fg, None);
        self.set(x, y + h - 1, '╰', fg, None);
        self.set(x + w - 1, y + h - 1, '╯', fg, None);
        if !title.is_empty() {
            let max = w.saturating_sub(6);
            let n = title.chars().count();
            let title: String = if n > max && max > 2 { format!("…{}", title.chars().skip(n - max + 1).collect::<String>()) } else { title.to_string() };
            let t = format!(" {title} ");
            self.put(x + 2, y, &t, title_fg, None, x + w - 1);
        }
    }

    fn paint(&self, p: &egui::Painter, o: Pos2, cw: f32, ch: f32, font: &FontId, base: Color32) {
        let full = Rect::from_min_size(o, Vec2::new(cw * self.cols as f32, ch * self.rows as f32));
        p.rect_filled(full.expand(400.0), 0.0, base);
        let px = |x: usize| (o.x + x as f32 * cw).round();
        let py = |y: usize| (o.y + y as f32 * ch).round();
        // backgrounds (runs)
        for y in 0..self.rows {
            let row = &self.cells[y * self.cols..(y + 1) * self.cols];
            let mut x = 0;
            while x < self.cols {
                let b = row[x].bg;
                let mut e = x + 1;
                while e < self.cols && row[e].bg == b {
                    e += 1;
                }
                if b != base {
                    p.rect_filled(Rect::from_min_max(Pos2::new(px(x), py(y)), Pos2::new(px(e), py(y + 1))), 0.0, b);
                }
                x = e;
            }
        }
        // text: every character exactly on its cell. Drawing whole words let the font's own
        // advance drift from the grid, which left gaps between differently coloured words.
        for y in 0..self.rows {
            let row = &self.cells[y * self.cols..(y + 1) * self.cols];
            for (x, c) in row.iter().enumerate() {
                if c.ch == ' ' {
                    continue;
                }
                let r = Rect::from_min_max(Pos2::new(px(x), py(y)), Pos2::new(px(x + 1), py(y + 1)));
                if (c.ch as u32) >= 0x2000 && draw_box_char(p, r, c.ch, c.fg) {
                    continue;
                }
                p.text(Pos2::new(r.center().x, r.top()), Align2::CENTER_TOP, c.ch, font.clone(), c.fg);
            }
        }
    }
}

/// Box drawing and block characters drawn exactly on the cell (terminals do the same),
/// so lines connect over rows of any height.
fn draw_box_char(p: &egui::Painter, r: Rect, c: char, col: Color32) -> bool {
    let t = (r.width() * 0.09).max(1.0).round();
    let cx = (r.center().x - t / 2.0).round();
    let cy = (r.center().y - t / 2.0).round();
    let h = |p: &egui::Painter, x0: f32, x1: f32, y: f32| p.rect_filled(Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1, y + t)), 0.0, col);
    let v = |p: &egui::Painter, y0: f32, y1: f32, x: f32| p.rect_filled(Rect::from_min_max(Pos2::new(x, y0), Pos2::new(x + t, y1)), 0.0, col);
    // single lines: (left, right, up, down)
    let arms = match c {
        '─' => Some((true, true, false, false)),
        '│' => Some((false, false, true, true)),
        '┌' | '╭' => Some((false, true, false, true)),
        '┐' | '╮' => Some((true, false, false, true)),
        '└' | '╰' => Some((false, true, true, false)),
        '┘' | '╯' => Some((true, false, true, false)),
        '├' => Some((false, true, true, true)),
        '┤' => Some((true, false, true, true)),
        '┬' => Some((true, true, false, true)),
        '┴' => Some((true, true, true, false)),
        '┼' => Some((true, true, true, true)),
        '╴' => Some((true, false, false, false)),
        '╶' => Some((false, true, false, false)),
        _ => None,
    };
    if let Some((l, rr, u, dn)) = arms {
        if l {
            h(p, r.left(), cx + t, cy);
        }
        if rr {
            h(p, cx, r.right(), cy);
        }
        if u {
            v(p, r.top(), cy + t, cx);
        }
        if dn {
            v(p, cy, r.bottom(), cx);
        }
        return true;
    }
    // double lines (logo etc.)
    let g = (t * 1.6).max(2.0).round();
    let (x1, x2) = (cx - g, cx + g);
    let (y1, y2) = (cy - g, cy + g);
    match c {
        '═' => {
            h(p, r.left(), r.right(), y1);
            h(p, r.left(), r.right(), y2);
        }
        '║' => {
            v(p, r.top(), r.bottom(), x1);
            v(p, r.top(), r.bottom(), x2);
        }
        '╔' => {
            h(p, x1, r.right(), y1);
            h(p, x2, r.right(), y2);
            v(p, y1, r.bottom(), x1);
            v(p, y2, r.bottom(), x2);
        }
        '╗' => {
            h(p, r.left(), x2 + t, y1);
            h(p, r.left(), x1 + t, y2);
            v(p, y1, r.bottom(), x2);
            v(p, y2, r.bottom(), x1);
        }
        '╚' => {
            h(p, x1, r.right(), y2);
            h(p, x2, r.right(), y1);
            v(p, r.top(), y2 + t, x1);
            v(p, r.top(), y1 + t, x2);
        }
        '╝' => {
            h(p, r.left(), x2 + t, y2);
            h(p, r.left(), x1 + t, y1);
            v(p, r.top(), y2 + t, x2);
            v(p, r.top(), y1 + t, x1);
        }
        '█' => {
            p.rect_filled(r, 0.0, col);
        }
        '▀' => {
            p.rect_filled(Rect::from_min_max(r.min, Pos2::new(r.right(), r.center().y.round())), 0.0, col);
        }
        '▄' => {
            p.rect_filled(Rect::from_min_max(Pos2::new(r.left(), r.center().y.round()), r.max), 0.0, col);
        }
        '▌' => {
            p.rect_filled(Rect::from_min_max(r.min, Pos2::new(r.center().x.round(), r.bottom())), 0.0, col);
        }
        '▐' => {
            p.rect_filled(Rect::from_min_max(Pos2::new(r.center().x.round(), r.top()), r.max), 0.0, col);
        }
        '▏' => {
            p.rect_filled(Rect::from_min_max(r.min, Pos2::new(r.left() + t.max(2.0), r.bottom())), 0.0, col);
        }
        '░' => {
            p.rect_filled(r, 0.0, col.gamma_multiply(0.25));
        }
        '▒' => {
            p.rect_filled(r, 0.0, col.gamma_multiply(0.5));
        }
        '▓' => {
            p.rect_filled(r, 0.0, col.gamma_multiply(0.75));
        }
        _ => return false,
    }
    true
}

// ====================================================================== state

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Screen {
    #[default]
    Home,
    Files,
    Edit,
    Tools,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum VMode {
    #[default]
    Normal,
    Insert,
    Visual,
    VisualLine,
    Command,
    Search,
}

pub enum PromptKind {
    NewFile,
    NewFolder,
    Rename(PathBuf),
    /// "really delete?" (Enter / y deletes, Esc / n cancels)
    Delete(PathBuf),
}

/// The little window that asks for a file name (n, N, F2 in the files list).
pub struct FilePrompt {
    pub kind: PromptKind,
    pub dir: PathBuf,
    pub text: String,
    /// cursor (char index)
    pub cur: usize,
    /// the first n chars are selected (typing replaces them)
    pub sel: Option<usize>,
}

/// "New Project" popup: name + language list (searchable).
pub struct TuiNewProject {
    pub name: String,
    pub cur: usize,
    /// 0 = name, 1 = language
    pub field: u8,
    pub search: String,
    /// index into project::TEMPLATES
    pub sel: usize,
    pub err: Option<String>,
}

#[derive(Default)]
pub struct FileList {
    pub dir: PathBuf,
    pub entries: Vec<(String, bool, PathBuf)>,
    pub sel: usize,
    pub scroll: usize,
    pub filter: String,
    pub filtering: bool,
    pub loaded: bool,
    pub outline: Vec<OutlineEntry>,
    pub outline_for: Option<PathBuf>,
    pub outline_focus: bool,
    pub outline_sel: usize,
}

#[derive(Default)]
pub struct TuiState {
    pub screen: Screen,
    pub mode: VMode,
    pub cmd: String,
    pub msg: Option<(String, bool)>,
    pub count: String,
    pub pending: String,
    pub reg: (String, bool),
    pub search: String,
    pub undo: HashMap<u64, Vec<(String, usize)>>,
    pub redo: HashMap<u64, Vec<(String, usize)>>,
    pub scroll: HashMap<u64, usize>,
    pub want_col: Option<usize>,
    pub home_sel: usize,
    pub files: FileList,
    pub prompt: Option<FilePrompt>,
    pub newproj: Option<TuiNewProject>,
    /// "Edit Project" popup: dialog state, field, cursor
    pub projedit: Option<(ProjectEditDlg, u8, usize)>,
    /// "Delete project?" confirmation
    pub projdel: Option<PathBuf>,
    /// start page: menu column focused (else the projects list)
    pub home_menu: bool,
    pub proj_sel: usize,
    pub home_filter: String,
    pub home_filtering: bool,
    /// "Open Project" list: selected row, filter
    pub projpick: Option<(usize, String)>,
    pub tree: bool,
    pub tree_focus: bool,
    pub tree_sel: usize,
    pub tree_open: std::collections::HashSet<PathBuf>,
    pub term_focus: bool,
    pub comp: Option<(usize, Vec<completion::Item>, usize)>,
    pub help: bool,
    pub theme_pick: Option<(usize, String)>,
    pub last_mouse: f64,
    pub mouse_pos: Option<Pos2>,
    pub hl: (u64, u64, Vec<crate::highlight::Span>),
    pub preview: Option<(PathBuf, Vec<String>)>,
    pub ed_geo: EdGeo,
    pub hits: Vec<(usize, usize, usize, Hit)>,
    pub dragging: bool,
    pub edit_kind: u8,
    /// terminal size in cells (0 = automatic): rows when at the bottom, cols when right
    pub term_rows: usize,
    pub term_cols: usize,
    /// the terminal's title bar is being dragged (move / resize)
    pub term_drag: bool,
    pub count_given: bool,
    pub started: bool,
    pub quit_msg: bool,
}

#[derive(Default, Clone, Copy)]
pub struct EdGeo {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    pub gutter: usize,
    pub top: usize,
}

#[derive(Clone, Debug)]
pub enum Hit {
    Tab(usize),
    Home(usize),
    HomeProj(usize),
    Tool(usize),
    File(usize),
    Tree(usize),
    Gui,
    Min,
    Max,
    Close,
    Drag,
    Term,
    TermBar,
    Outline(usize),
}

const LOGO: [&str; 5] = [
    "██   ██    ██████    ██    ██",
    "██  ██    ██    ██   ██    ██",
    "█████     ████████   ██    ██",
    "██  ██    ██    ██    ██  ██ ",
    "██   ██   ██    ██     ████  ",
];

/// Key tokens (typed characters and special keys).
#[derive(Clone, Copy, PartialEq, Debug)]
enum K {
    Ch(char),
    Esc,
    Enter,
    Bs,
    Del,
    Tab,
    STab,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PgUp,
    PgDn,
    Ctrl(char),
    Alt(char),
    AltShift(char),
    /// Arrow / Home / End with Ctrl and/or Shift: direction h j k l 0 $
    Mv(char, bool, bool),
    F(u8),
}

impl K {
    /// Modified arrows behave like plain ones in menus.
    fn plain(self) -> K {
        match self {
            K::Mv('h', ..) => K::Left,
            K::Mv('l', ..) => K::Right,
            K::Mv('k', ..) => K::Up,
            K::Mv('j', ..) => K::Down,
            K::Mv('0', ..) => K::Home,
            K::Mv('$', ..) => K::End,
            k => k,
        }
    }
}

fn key_token(key: Key, m: Modifiers) -> Option<K> {
    let letter = || {
        let n = key.name();
        if n.len() == 1 { n.chars().next().map(|c| c.to_ascii_lowercase()) } else { None }
    };
    if m.alt && !m.ctrl {
        let c = match key {
            Key::ArrowLeft => '<',
            Key::ArrowRight => '>',
            Key::ArrowUp => '^',
            Key::ArrowDown => 'v',
            Key::Comma => ',',
            _ => letter()?,
        };
        return Some(if m.shift { K::AltShift(c) } else { K::Alt(c) });
    }
    let ctrl = m.ctrl || m.command;
    if ctrl || m.shift {
        let dir = match key {
            Key::ArrowLeft => Some('h'),
            Key::ArrowRight => Some('l'),
            Key::ArrowUp => Some('k'),
            Key::ArrowDown => Some('j'),
            Key::Home => Some('0'),
            Key::End => Some('$'),
            _ => None,
        };
        if let Some(d) = dir {
            return Some(K::Mv(d, ctrl, m.shift));
        }
    }
    if ctrl {
        return match key {
            Key::Space => Some(K::Ctrl(' ')),
            Key::Backspace => Some(K::Ctrl('⌫')),
            _ => letter().map(K::Ctrl),
        };
    }
    Some(match key {
        Key::Escape => K::Esc,
        Key::Enter => K::Enter,
        Key::Backspace => K::Bs,
        Key::Delete => K::Del,
        Key::Tab if m.shift => K::STab,
        Key::Tab => K::Tab,
        Key::ArrowLeft => K::Left,
        Key::ArrowRight => K::Right,
        Key::ArrowUp => K::Up,
        Key::ArrowDown => K::Down,
        Key::Home => K::Home,
        Key::End => K::End,
        Key::PageUp => K::PgUp,
        Key::PageDown => K::PgDn,
        Key::F2 => K::F(2),
        _ => return None,
    })
}

// ====================================================================== text helpers

fn cls(c: char) -> u8 {
    if c.is_whitespace() {
        0
    } else if c.is_alphanumeric() || c == '_' {
        1
    } else {
        2
    }
}

fn line_start(cs: &[char], i: usize) -> usize {
    let mut s = i.min(cs.len());
    while s > 0 && cs[s - 1] != '\n' {
        s -= 1;
    }
    s
}

fn line_end(cs: &[char], i: usize) -> usize {
    let mut e = i.min(cs.len());
    while e < cs.len() && cs[e] != '\n' {
        e += 1;
    }
    e
}

fn line_col(cs: &[char], i: usize) -> (usize, usize) {
    let i = i.min(cs.len());
    let line = cs[..i].iter().filter(|c| **c == '\n').count();
    (line, i - line_start(cs, i))
}

fn idx_of(cs: &[char], line: usize, col: usize) -> usize {
    let mut l = 0;
    let mut i = 0;
    while l < line && i < cs.len() {
        if cs[i] == '\n' {
            l += 1;
        }
        i += 1;
    }
    let e = line_end(cs, i);
    (i + col).min(e)
}

fn line_count(cs: &[char]) -> usize {
    cs.iter().filter(|c| **c == '\n').count() + 1
}

/// Normal mode: the cursor sits on a character, not behind the last one.
fn clamp_normal(cs: &[char], i: usize) -> usize {
    let s = line_start(cs, i);
    let e = line_end(cs, i);
    if e > s { i.min(e - 1) } else { s }
}

fn word_fwd(cs: &[char], mut i: usize) -> usize {
    let n = cs.len();
    if i >= n {
        return n;
    }
    let c0 = cls(cs[i]);
    if c0 != 0 {
        while i < n && cls(cs[i]) == c0 {
            i += 1;
        }
    }
    while i < n && cls(cs[i]) == 0 {
        i += 1;
    }
    i
}

fn word_back(cs: &[char], mut i: usize) -> usize {
    if i == 0 {
        return 0;
    }
    i -= 1;
    while i > 0 && cls(cs[i]) == 0 {
        i -= 1;
    }
    let c0 = cls(cs[i]);
    while i > 0 && cls(cs[i - 1]) == c0 {
        i -= 1;
    }
    i
}

fn word_end(cs: &[char], mut i: usize) -> usize {
    let n = cs.len();
    if n == 0 {
        return 0;
    }
    i = (i + 1).min(n - 1);
    while i < n - 1 && cls(cs[i]) == 0 {
        i += 1;
    }
    let c0 = cls(cs[i]);
    while i + 1 < n && cls(cs[i + 1]) == c0 {
        i += 1;
    }
    i
}

fn first_non_blank(cs: &[char], i: usize) -> usize {
    let mut s = line_start(cs, i);
    let e = line_end(cs, i);
    while s < e && (cs[s] == ' ' || cs[s] == '\t') {
        s += 1;
    }
    s
}

/// Display column of char index (tabs expanded).
fn disp_col(cs: &[char], i: usize, tab: usize) -> usize {
    let s = line_start(cs, i);
    let mut col = 0;
    for c in &cs[s..i.min(cs.len())] {
        col = if *c == '\t' { (col / tab + 1) * tab } else { col + 1 };
    }
    col
}

fn idx_at_disp(cs: &[char], line: usize, dcol: usize, tab: usize) -> usize {
    let s = idx_of(cs, line, 0);
    let e = line_end(cs, s);
    let mut col = 0;
    let mut i = s;
    while i < e {
        let w = if cs[i] == '\t' { (col / tab + 1) * tab - col } else { 1 };
        if col + w > dcol {
            break;
        }
        col += w;
        i += 1;
    }
    i
}

// ====================================================================== app integration

impl App {
    pub fn tui_active(&self) -> bool {
        self.settings.str("workbench.mode") == "tui"
    }

    fn tui_theme(&self) -> TuiTheme {
        let name = self.settings.str("tui.theme");
        if name == "IDE theme" {
            return from_ide(&self.theme);
        }
        themes().into_iter().find(|t| t.name == name).unwrap_or_else(|| themes().remove(0))
    }

    pub fn tui_switch_to_gui(&mut self) {
        // hand cursor positions over to the GUI editor
        for t in self.tabs.iter_mut() {
            if let Some(d) = t.doc_mut() {
                d.pending_sel = Some(d.sel);
                d.reveal = Some(true);
            }
        }
        self.settings.set("workbench.mode", serde_json::json!("gui"));
        self.toast("GUI mode. Alt+Shift+M switches back to the TUI.", Level::Info);
    }

    fn tui_msg(&mut self, s: impl Into<String>, err: bool) {
        self.tui.msg = Some((s.into(), err));
    }

    fn cur_doc_id(&self) -> Option<u64> {
        self.active_doc().map(|d| d.id)
    }

    fn chars(&self) -> Vec<char> {
        self.active_doc().map(|d| d.text.chars().collect()).unwrap_or_default()
    }

    fn cursor(&self) -> usize {
        self.active_doc().map(|d| d.sel.1).unwrap_or(0)
    }

    fn set_cursor(&mut self, i: usize) {
        if let Some(d) = self.active_doc_mut() {
            let anchor = d.sel.0;
            d.sel = (anchor, i);
        }
    }

    fn set_cursor_anchor(&mut self, a: usize, i: usize) {
        if let Some(d) = self.active_doc_mut() {
            d.sel = (a, i);
        }
    }

    /// Vim-style Normal/Insert modes? Off by default: the TUI is then always in write mode.
    fn vim(&self) -> bool {
        self.settings.bool("tui.vimMode")
    }

    /// Remember the text for undo (before a change).
    fn snap(&mut self) {
        let Some(d) = self.active_doc() else { return };
        let (id, text, cur) = (d.id, d.text.clone(), d.sel.1);
        let st = self.tui.undo.entry(id).or_default();
        if st.last().map(|(t, _)| *t == text).unwrap_or(false) {
            return;
        }
        st.push((text, cur));
        if st.len() > 500 {
            st.remove(0);
        }
        self.tui.redo.remove(&id);
    }

    fn set_text(&mut self, text: String, cur: usize) {
        let now = self.ctx.input(|i| i.time);
        if let Some(d) = self.active_doc_mut() {
            if d.text != text {
                d.text = text;
                d.mark_changed(now);
            }
            d.sel = (cur, cur);
        }
    }

    fn undo(&mut self, redo: bool) {
        let Some(d) = self.active_doc() else { return };
        let (id, text, cur) = (d.id, d.text.clone(), d.sel.1);
        let (from, to) = if redo { (&mut self.tui.redo, &mut self.tui.undo) } else { (&mut self.tui.undo, &mut self.tui.redo) };
        let Some((t, c)) = from.get_mut(&id).and_then(|v| v.pop()) else {
            self.tui_msg(if redo { "Already at newest change" } else { "Already at oldest change" }, false);
            return;
        };
        to.entry(id).or_default().push((text, cur));
        let cs: Vec<char> = t.chars().collect();
        let c = if self.vim() { clamp_normal(&cs, c) } else { c.min(cs.len()) };
        self.set_text(t, c);
    }

    // ------------------------------------------------------------------ main entry

    pub fn tui_update(&mut self, ctx: &egui::Context) {
        let th = self.tui_theme();
        let now = ctx.input(|i| i.time);
        if !self.tui.started {
            self.tui.started = true;
            self.tui.tree = self.settings.bool("tui.tree");
            self.tui.screen = if self.tabs.iter().any(|t| t.doc().is_some()) { Screen::Edit } else { Screen::Home };
            self.tui.mode = VMode::Normal;
            // GUI tabs like Settings / Welcome don't exist here
            if let Some(i) = self.tabs.iter().position(|t| t.doc().is_some()) {
                if self.active_doc().is_none() {
                    self.set_active(i);
                }
            }
        }
        if self.active_doc().is_none() {
            if let Some(i) = self.tabs.iter().position(|t| t.doc().is_some()) {
                self.set_active(i);
            } else if self.tui.screen == Screen::Edit && !(self.panel_visible && !self.terminals.is_empty()) {
                // no buffer: show the files - unless the terminal is open (it may be used alone)
                self.tui.screen = Screen::Files;
            }
        }

        if !self.vim() && self.tui.screen == Screen::Edit && matches!(self.tui.mode, VMode::Normal | VMode::Visual | VMode::VisualLine) {
            self.tui.mode = VMode::Insert;
            self.tui.pending.clear();
            self.tui.count.clear();
        }

        // metrics
        let size = self.settings.int("tui.fontSize").max(8) as f32;
        let font = FontId::new(size, crate::fonts::tui_family_id());
        let cw = ctx.fonts(|f| f.glyph_width(&font, 'M')).max(4.0);
        let chh = (size * crate::fonts::TUI_CELL_H).round();
        let screen = ctx.screen_rect();
        let cols = ((screen.width() - 4.0) / cw).floor().max(20.0) as usize;
        let rows = ((screen.height() - 2.0) / chh).floor().max(8.0) as usize;
        let origin = Pos2::new(((screen.width() - cols as f32 * cw) / 2.0).floor(), ((screen.height() - rows as f32 * chh) / 2.0).floor());

        // ---- input
        let events = ctx.input_mut(|i| std::mem::take(&mut i.events));
        let alt_used = events.iter().any(|e| matches!(e, Event::Key { pressed: true, modifiers, .. } if modifiers.alt && !modifiers.ctrl));
        let mut toks: Vec<K> = Vec::new();
        let mut pastes: Vec<String> = Vec::new();
        let mut copy = false;
        let mut cut = false;
        for ev in &events {
            match ev {
                Event::Text(t) if !alt_used => toks.extend(t.chars().map(K::Ch)),
                Event::Key { key, pressed: true, modifiers, .. } => {
                    if let Some(k) = key_token(*key, *modifiers) {
                        toks.push(k);
                    }
                }
                Event::Paste(t) => pastes.push(t.clone()),
                Event::Copy => copy = true,
                Event::Cut => cut = true,
                Event::PointerMoved(p) => {
                    if self.tui.mouse_pos.map(|q| q.distance(*p) > 2.0).unwrap_or(true) {
                        self.tui.last_mouse = now;
                    }
                    self.tui.mouse_pos = Some(*p);
                }
                _ => {}
            }
        }
        if !toks.is_empty() || !pastes.is_empty() || copy || cut {
            self.tui.msg = if matches!(self.tui.msg, Some((_, true))) && toks.is_empty() { self.tui.msg.take() } else { None };
        }

        // terminal pane has the keyboard
        let term_visible = self.panel_visible && !self.terminals.is_empty();
        if !term_visible {
            self.tui.term_focus = false;
        }
        if self.tui.term_focus && self.tui.screen == Screen::Edit {
            let mut rest = Vec::new();
            let mut fwd = Vec::new();
            for ev in &events {
                let global = matches!(ev, Event::Key { modifiers, pressed: true, .. } if modifiers.alt && !modifiers.ctrl);
                if global { rest.push(ev.clone()) } else { fwd.push(ev.clone()) }
            }
            let at = self.active_term.min(self.terminals.len().saturating_sub(1));
            if let Some(t) = self.terminals.get_mut(at) {
                t.feed(ctx, &fwd);
            }
            toks.retain(|k| matches!(k, K::Alt(_) | K::AltShift(_)));
            pastes.clear();
            copy = false;
            cut = false;
        }

        for k in toks {
            let in_text = self.tui.screen == Screen::Edit && !(self.tui.tree && self.tui.tree_focus) && !matches!(self.tui.mode, VMode::Command | VMode::Search);
            let k = if in_text { k } else { k.plain() };
            if self.tui.newproj.is_some() {
                self.newproj_key(k);
                continue;
            }
            if self.tui.projedit.is_some() {
                self.projedit_key(k);
                continue;
            }
            if self.tui.projdel.is_some() {
                self.projdel_key(k);
                continue;
            }
            if self.tui.projpick.is_some() {
                self.projpick_key(k);
                continue;
            }
            if self.tui.prompt.is_some() {
                if self.tui.screen == Screen::Files {
                    self.prompt_key(k);
                    continue;
                }
                self.tui.prompt = None;
            }
            if self.tui_global_key(k) {
                continue;
            }
            if self.tui.theme_pick.is_some() {
                self.theme_pick_key(k);
                continue;
            }
            if self.tui.help {
                if matches!(k, K::Esc | K::Enter | K::Ch('q') | K::Ch(' ')) {
                    self.tui.help = false;
                }
                continue;
            }
            if self.updater.popup {
                self.update_popup_key(k);
                continue;
            }
            match self.tui.screen {
                Screen::Home => self.home_key(k),
                Screen::Files => self.files_key(k),
                Screen::Tools => self.tools_key(k),
                Screen::Edit => {
                    if self.tui.tree && self.tui.tree_focus {
                        self.tree_key(k);
                    } else {
                        self.edit_key(k);
                    }
                }
            }
            if !self.tui_active() {
                return;
            }
        }
        if self.tui.screen == Screen::Edit && !self.tui.term_focus {
            for p in pastes {
                self.tui_paste(&p);
            }
            if copy || cut {
                self.tui_copy(ctx, cut);
            }
        } else if let Some((d, f, cur)) = self.tui.projedit.as_mut() {
            for p in &pastes {
                for c in p.lines().next().unwrap_or("").chars() {
                    match *f {
                        0 => edit_text(&mut d.name, cur, K::Ch(c)),
                        2 => edit_text(&mut d.build, cur, K::Ch(c)),
                        3 => edit_text(&mut d.run, cur, K::Ch(c)),
                        _ => false,
                    };
                }
            }
        } else if let Some(np) = self.tui.newproj.as_mut() {
            if np.field == 0 {
                for p in &pastes {
                    for c in p.lines().next().unwrap_or("").chars() {
                        np.name.insert(np.name.char_indices().nth(np.cur).map(|(b, _)| b).unwrap_or(np.name.len()), c);
                        np.cur += 1;
                    }
                }
            }
        } else if self.tui.screen == Screen::Files && self.tui.mode != VMode::Command {
            if self.tui.prompt.is_some() {
                for p in pastes {
                    self.prompt_paste(&p);
                }
            } else if !self.tui.files.filtering {
                if copy || cut {
                    self.files_clip(cut);
                }
                if !pastes.is_empty() {
                    self.files_paste();
                }
            }
        }

        // ---- draw
        let mut g = Grid::new(cols, rows, th.fg, th.bg);
        self.tui.hits.clear();
        match self.tui.screen {
            Screen::Home => self.draw_home(&mut g, &th),
            Screen::Files => self.draw_files(&mut g, &th),
            Screen::Tools => self.draw_tools(&mut g, &th),
            Screen::Edit => self.draw_edit(&mut g, &th, now),
        }
        if self.tui.prompt.is_some() {
            self.draw_prompt(&mut g, &th);
        }
        if self.tui.projpick.is_some() {
            self.draw_projpick(&mut g, &th);
        }
        if self.tui.newproj.is_some() {
            self.draw_newproj(&mut g, &th);
        }
        if self.tui.projedit.is_some() {
            self.draw_projedit(&mut g, &th);
        }
        if let Some(p) = self.tui.projdel.clone() {
            let name = format!("project {}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
            self.draw_delete_confirm(&mut g, &th, &p, &name);
        }
        if self.tui.help {
            draw_help(&mut g, &th);
        }
        if let Some((sel, _)) = self.tui.theme_pick.clone() {
            self.draw_theme_pick(&mut g, &th, sel);
        }
        if self.updater.popup {
            self.draw_update_popup(&mut g, &th);
        }
        // panic button + window controls: only while the mouse moves
        let mouse_recent = now - self.tui.last_mouse < 2.0;
        if mouse_recent {
            let items: [(&str, Hit); 4] = [(" \u{eb7f} GUI ", Hit::Gui), (" \u{eaba} ", Hit::Min), (" \u{eab9} ", Hit::Max), (" \u{ea76} ", Hit::Close)];
            let w: usize = items.iter().map(|(s, _)| s.chars().count()).sum();
            let mut x = cols.saturating_sub(w);
            for (s, hit) in items {
                let n = s.chars().count();
                let (fg, bg) = if matches!(hit, Hit::Gui) { (th.bg, th.command) } else { (th.fg, th.panel) };
                g.put(x, 0, s, fg, Some(bg), cols);
                self.tui.hits.push((x, 0, n, hit));
                x += n;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }

        let resp = egui::CentralPanel::default().frame(egui::Frame::NONE.fill(th.bg)).show(ctx, |ui| {
            let painter = ui.painter().clone();
            g.paint(&painter, origin, cw, chh, &font, th.bg);
            // cursor shape for insert mode: a thin bar like terminals draw it
            if self.tui.screen == Screen::Edit && self.tui.mode == VMode::Insert && !self.tui.term_focus && !self.tui.tree_focus {
                if let Some((cx, cy)) = self.insert_cursor_cell() {
                    let r = Rect::from_min_size(Pos2::new(origin.x + cx as f32 * cw, origin.y + cy as f32 * chh), Vec2::new((cw * 0.12).max(2.0).round(), chh));
                    painter.rect_filled(r, CornerRadius::ZERO, th.insert);
                }
            }
            ui.interact(screen, Id::new("tui-surface"), Sense::click_and_drag())
        });
        self.tui_mouse(ctx, &resp.inner, origin, cw, chh, cols, rows);
    }

    fn insert_cursor_cell(&self) -> Option<(usize, usize)> {
        let d = self.active_doc()?;
        let cs: Vec<char> = d.text.chars().collect();
        let g = self.tui.ed_geo;
        let (l, _) = line_col(&cs, d.sel.1);
        let tab = EditorSettings::from(&self.settings).tab_size.max(1);
        let dc = disp_col(&cs, d.sel.1, tab);
        if l < g.top || l >= g.top + g.h {
            return None;
        }
        Some((g.x + g.gutter + dc, g.y + l - g.top))
    }

    // ------------------------------------------------------------------ global keys

    fn tui_global_key(&mut self, k: K) -> bool {
        // Alt+arrows move the focus between tree, editor and terminal
        if let K::Alt(d @ ('<' | '>' | '^' | 'v')) = k {
            if self.tui_focus_dir(d) {
                return true;
            }
        }
        match k {
            K::AltShift('m') => {
                self.tui_switch_to_gui();
                true
            }
            K::Alt('f') if self.tui.screen == Screen::Edit && !self.tui.term_focus && self.active_doc().is_some() => {
                self.ex("format");
                true
            }
            K::AltShift('p') => {
                let ctx = self.ctx.clone();
                self.run_cmd(&ctx, "workbench.action.terminal.togglePosition");
                self.tui.term_focus = true;
                self.tui.screen = Screen::Edit;
                true
            }
            K::Ctrl('s') => {
                self.tui_write(None);
                true
            }
            K::Alt('r') => {
                self.save_all(false);
                self.run();
                self.tui.screen = Screen::Edit;
                true
            }
            K::AltShift('r') => {
                self.save_all(false);
                self.run_file();
                true
            }
            K::Alt('x') => {
                self.stop_run();
                true
            }
            K::Alt('t') => {
                self.tui_toggle_term();
                true
            }
            K::Alt('b') => {
                self.tui.tree = !self.tui.tree;
                self.tui.tree_focus = self.tui.tree;
                true
            }
            K::Alt('<') | K::Ctrl('a') => {
                self.tui_cycle_buffer(false);
                if self.active_doc().is_some() {
                    self.tui.screen = Screen::Edit;
                }
                true
            }
            K::Ctrl('w') if self.tui.screen == Screen::Edit && self.active_doc().is_some() => {
                // like closing a tab: unsaved changes are kept and reported
                if self.tui.mode == VMode::Insert && self.vim() {
                    self.leave_insert();
                }
                self.tui.mode = VMode::Normal;
                if self.active_doc().map(|d| d.dirty).unwrap_or(false) {
                    let m = if self.vim() { "Unsaved changes: :wq saves and closes, :q! closes without saving" } else { "Unsaved changes: Ctrl+S saves, then Ctrl+W closes  ·  Ctrl+P q! closes without saving" };
                    self.tui_msg(m, true);
                } else if self.tabs.iter().filter(|t| t.doc().is_some()).count() > 1 {
                    // more tabs open: stay in the editor on the neighbour tab
                    let a = self.active;
                    self.close_tab(a, true);
                    if self.active_doc().is_none() {
                        self.tui_cycle_buffer(false);
                    }
                    self.tui.comp = None;
                } else {
                    self.tui_close_buffer(false);
                }
                true
            }
            K::Ctrl('e') if self.tui.screen == Screen::Edit => {
                // like quitting, but the file stays open (Ctrl+A/D or Esc bring it back)
                if self.tui.mode == VMode::Insert && self.vim() {
                    self.leave_insert();
                }
                self.tui.mode = VMode::Normal;
                self.tui.comp = None;
                self.tui.term_focus = false;
                let closed = self.active_doc().and_then(|d| d.path.clone());
                match closed.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)) {
                    Some(dir) => {
                        self.load_dir(dir, closed.as_deref());
                        self.tui.screen = Screen::Files;
                    }
                    None => self.tui_open_files(None),
                }
                true
            }
            K::Ctrl('e') if self.tui.screen == Screen::Files && self.active_doc().is_some() => {
                // Ctrl+E toggles: from the files back to the open file
                self.tui.files.filtering = false;
                self.tui.screen = Screen::Edit;
                true
            }
            K::Ctrl('d') => {
                self.tui_cycle_buffer(true);
                if self.active_doc().is_some() {
                    self.tui.screen = Screen::Edit;
                }
                true
            }
            K::Alt('>') => {
                self.tui_cycle_buffer(true);
                true
            }
            K::Alt('h') | K::Ctrl('?') => {
                self.tui.help = !self.tui.help;
                true
            }
            K::Alt('c') => {
                self.open_theme_pick();
                true
            }
            _ => false,
        }
    }

    /// Move the focus to the area in direction d ('<' '>' '^' 'v'). false = nothing there.
    fn tui_focus_dir(&mut self, d: char) -> bool {
        if self.tui.screen != Screen::Edit {
            return false;
        }
        let term = self.panel_visible && !self.terminals.is_empty();
        let right = term && self.panel_right;
        let bottom = term && !self.panel_right;
        let tree = self.tui.tree && self.workspace().is_some();
        #[derive(PartialEq)]
        enum A { Tree, Ed, Term }
        let now = if self.tui.term_focus { A::Term } else if tree && self.tui.tree_focus { A::Tree } else { A::Ed };
        let to = match (d, now) {
            ('<', A::Term) if right => A::Ed,
            ('<', A::Ed) if tree => A::Tree,
            ('>', A::Tree) => A::Ed,
            ('>', A::Ed) if right => A::Term,
            ('^', A::Term) if bottom => A::Ed,
            ('v', A::Ed | A::Tree) if bottom => A::Term,
            _ => return false,
        };
        self.tui.term_focus = to == A::Term;
        self.tui.tree_focus = to == A::Tree;
        if to != A::Term && matches!(self.tui.mode, VMode::Command | VMode::Search) {
            self.tui.mode = VMode::Normal;
        }
        true
    }

    fn tui_toggle_term(&mut self) {
        let visible = self.panel_visible && !self.terminals.is_empty();
        if visible && self.tui.term_focus {
            self.panel_visible = false;
            self.tui.term_focus = false;
        } else {
            if self.terminals.is_empty() {
                let cwd = self.workspace();
                self.new_terminal(cwd);
            }
            self.panel_visible = true;
            self.tui.term_focus = true;
            self.tui.screen = Screen::Edit;
            if self.active_doc().is_none() {
                self.tui.tree = true;
            }
        }
    }

    fn tui_cycle_buffer(&mut self, fwd: bool) {
        let docs: Vec<usize> = (0..self.tabs.len()).filter(|i| self.tabs[*i].doc().is_some()).collect();
        if docs.is_empty() {
            return;
        }
        let pos = docs.iter().position(|i| *i == self.active).unwrap_or(0);
        let n = docs.len();
        let next = if fwd { docs[(pos + 1) % n] } else { docs[(pos + n - 1) % n] };
        self.set_active(next);
        self.tui.mode = VMode::Normal;
        self.tui.comp = None;
    }

    // ------------------------------------------------------------------ home

    fn home_items(&self) -> Vec<(&'static str, String, &'static str, &'static str)> {
        // (icon, label, key, action)
        let mut v = vec![
            (icons::FOLDER_OPENED, "Files".to_string(), "f", "files"),
            (icons::NEW_FOLDER, "New project".to_string(), "p", "newproj"),
            (icons::FOLDER_OPENED, "Open project".to_string(), "l", "openproj"),
            (icons::NEW_FILE, "New file".to_string(), "n", "new"),
            (icons::FOLDER, "Open folder".to_string(), "o", "open"),
        ];
        if self.active_doc().is_some() {
            v.insert(0, (icons::EDIT, "Back to editor".to_string(), "b", "back"));
        }
        v.push((icons::TERMINAL, "Terminal".to_string(), "t", "term"));
        v.push((icons::TOOLS, "Tools (Java, languages)".to_string(), "i", "tools"));
        v.push((icons::COLOR_MODE, "Theme".to_string(), "c", "theme"));
        v.push((icons::QUESTION, "Keys / help".to_string(), "h", "help"));
        v.push((icons::EYE, "Switch to GUI".to_string(), "g", "gui"));
        v.push((icons::CLOSE, "Quit".to_string(), "q", "quit"));
        v
    }

    fn recent_items(&self) -> Vec<PathBuf> {
        self.recent_folders.iter().take(5).cloned().collect()
    }

    fn home_projects(&self) -> Vec<(PathBuf, String, std::time::SystemTime)> {
        let q = self.tui.home_filter.to_lowercase();
        crate::project::list_projects_full()
            .into_iter()
            .filter(|(p, lang, _)| q.is_empty() || p.file_name().map(|n| n.to_string_lossy().to_lowercase().contains(&q)).unwrap_or(false) || lang.contains(&q))
            .collect()
    }

    fn home_key(&mut self, k: K) {
        let items = self.home_items();
        let recent = self.recent_items();
        let projects = self.home_projects();
        let n = items.len() + recent.len();
        if self.tui.home_filtering {
            match k {
                K::Esc => {
                    self.tui.home_filter.clear();
                    self.tui.home_filtering = false;
                }
                K::Enter | K::Down | K::Tab => self.tui.home_filtering = false,
                K::Bs => {
                    self.tui.home_filter.pop();
                }
                K::Ch(c) => {
                    self.tui.home_filter.push(c);
                    self.tui.proj_sel = 0;
                }
                _ => {}
            }
            return;
        }
        let in_projects = !self.tui.home_menu && (!projects.is_empty() || !self.tui.home_filter.is_empty());
        if in_projects {
            let m = projects.len();
            let cur = projects.get(self.tui.proj_sel.min(m.saturating_sub(1))).map(|p| p.0.clone());
            match k {
                K::Ch('w') | K::Ch('W') | K::Up | K::Ch('k') if m > 0 => self.tui.proj_sel = (self.tui.proj_sel + m - 1) % m,
                K::Ch('s') | K::Ch('S') | K::Down | K::Ch('j') if m > 0 => self.tui.proj_sel = (self.tui.proj_sel + 1) % m,
                K::Tab | K::Left | K::Ch('a') | K::Ch('A') => self.tui.home_menu = true,
                K::Ch(' ') | K::Ch('d') | K::Ch('D') | K::Enter | K::Right => {
                    if let Some(p) = cur {
                        self.tui_open_project_at(&p);
                    }
                }
                K::Ch('/') | K::Ch('f') => self.tui.home_filtering = true,
                K::Ch('p') | K::Ch('n') | K::Ch('N') => self.tui_new_project(),
                K::Ch('r') | K::F(2) => {
                    if let Some(p) = cur {
                        self.tui_edit_project(&p, true);
                    }
                }
                K::Ch('e') | K::Ch('E') => {
                    if let Some(p) = cur {
                        self.tui_edit_project(&p, false);
                    }
                }
                K::Ch('x') | K::Del => {
                    if let Some(p) = cur {
                        self.tui.projdel = Some(p);
                    }
                }
                K::Ch('o') => {
                    if let Some(p) = cur {
                        self.reveal_in_os(&p);
                    }
                }
                K::Esc => {
                    if !self.tui.home_filter.is_empty() {
                        self.tui.home_filter.clear();
                    } else if self.active_doc().is_some() {
                        self.tui.screen = Screen::Edit;
                    }
                }
                K::Ch(':') => {
                    // without an open file the command line lives in the files screen
                    if self.active_doc().is_some() {
                        self.tui.screen = Screen::Edit;
                    } else {
                        self.tui_open_files(None);
                    }
                    self.tui.mode = VMode::Command;
                    self.tui.cmd.clear();
                }
                K::Ch(c) => {
                    // the menu's letters work from here too
                    if let Some(i) = items.iter().position(|it| it.2.starts_with(c)) {
                        self.home_activate(i);
                    }
                }
                _ => {}
            }
            return;
        }
        match k {
            K::Ch('w') | K::Ch('W') | K::Up | K::Ch('k') => self.tui.home_sel = (self.tui.home_sel + n - 1) % n,
            K::Ch('s') | K::Ch('S') | K::Down | K::Ch('j') => self.tui.home_sel = (self.tui.home_sel + 1) % n,
            K::Tab | K::Right => {
                if !projects.is_empty() {
                    self.tui.home_menu = false;
                }
            }
            K::Ch(' ') | K::Ch('e') | K::Ch('E') | K::Enter | K::Ch('d') => self.home_activate(self.tui.home_sel),
            K::Ch(':') => {
                // without an open file the command line lives in the files screen
                if self.active_doc().is_some() {
                    self.tui.screen = Screen::Edit;
                } else {
                    self.tui_open_files(None);
                }
                self.tui.mode = VMode::Command;
                self.tui.cmd.clear();
            }
            K::Esc => {
                if self.active_doc().is_some() {
                    self.tui.screen = Screen::Edit;
                }
            }
            K::Ch(c) => {
                if let Some(i) = items.iter().position(|it| it.2.starts_with(c)) {
                    self.home_activate(i);
                } else if let Some(dg) = c.to_digit(10) {
                    let i = dg as usize;
                    if i >= 1 && i <= recent.len() {
                        self.home_activate(items.len() + i - 1);
                    }
                }
            }
            _ => {}
        }
    }

    fn tui_open_project_at(&mut self, p: &Path) {
        self.open_project(p);
        if self.active_doc().is_some() {
            self.tui.screen = Screen::Edit;
            self.tui.mode = VMode::Normal;
            self.tui.files.loaded = false;
            self.tui_msg("Project opened  ·  Ctrl+E files  ·  Alt+R runs it", false);
        } else {
            let src = p.join("src");
            self.tui_open_files(Some(if src.is_dir() { src } else { p.to_path_buf() }));
            self.tui_msg("Project opened  ·  D/Enter opens a file  ·  Alt+R runs it", false);
        }
    }

    fn home_activate(&mut self, i: usize) {
        let items = self.home_items();
        let recent = self.recent_items();
        if i >= items.len() {
            if let Some(p) = recent.get(i - items.len()).cloned() {
                self.open_folder(&p);
                self.tui_open_files(Some(p));
            }
            return;
        }
        match items[i].3 {
            "back" => self.tui.screen = Screen::Edit,
            "files" => self.tui_open_files(None),
            "newproj" => self.tui_new_project(),
            "openproj" => self.tui_open_project(),
            "new" => {
                self.tui_open_files(None);
                self.open_prompt(PromptKind::NewFile);
            }
            "open" => {
                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                    self.open_folder(&p);
                    self.tui_open_files(Some(p));
                }
            }
            "term" => self.tui_toggle_term(),
            "tools" => self.tui_open_tools(),
            "theme" => self.open_theme_pick(),
            "help" => self.tui.help = true,
            "gui" => self.tui_switch_to_gui(),
            "quit" => self.tui_quit_app(false),
            _ => {}
        }
    }

    fn tui_quit_app(&mut self, force: bool) {
        let dirty = self.tabs.iter().filter(|t| t.doc().map(|d| d.dirty).unwrap_or(false)).count();
        if dirty > 0 && !force {
            self.tui_msg(format!("E37: {dirty} buffer(s) not saved  (:wa saves all, :qa! quits anyway)"), true);
            return;
        }
        self.allow_close = true;
        self.save_session();
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn draw_home(&mut self, g: &mut Grid, th: &TuiTheme) {
        let (cols, rows) = (g.cols, g.rows);
        self.draw_topline(g, th, "HOME");
        let items = self.home_items();
        let recent = self.recent_items();
        let projects = self.home_projects();
        if projects.is_empty() && self.tui.home_filter.is_empty() {
            self.tui.home_menu = true;
        }
        let n = items.len() + recent.len();
        self.tui.home_sel = self.tui.home_sel.min(n.saturating_sub(1));
        self.tui.proj_sel = self.tui.proj_sel.min(projects.len().saturating_sub(1));
        let menu_focus = self.tui.home_menu;
        // logo
        let compact = rows < 32;
        let mut y = if compact { 2 } else { 2 + (rows.saturating_sub(36)) / 3 };
        if !compact {
            let lw = LOGO[0].chars().count();
            let lx = cols.saturating_sub(lw) / 2;
            for (i, l) in LOGO.iter().enumerate() {
                let col = if i < 2 { th.accent } else if i < 4 { crate::workbench::mix(th.accent, th.accent2, 0.5) } else { th.accent2 };
                g.put(lx, y + i, l, col, None, cols);
            }
            y += LOGO.len();
        }
        let sub = "lightweight java ide  ·  terminal mode";
        g.put(cols.saturating_sub(sub.len()) / 2, y, sub, th.dim, None, cols);
        y += 2;
        // two panels: menu | projects
        let mw = 36.min(cols.saturating_sub(4));
        let pw = (cols.saturating_sub(mw + 7)).min(76);
        let side = pw >= 30;
        let total = if side { mw + 3 + pw } else { mw };
        let x = cols.saturating_sub(total) / 2;
        let ph = rows.saturating_sub(y + 2).max(6);
        // ---- menu
        let mut my = y;
        g.put(x + 1, my, "Start", if menu_focus { th.accent } else { th.dim }, None, x + mw);
        my += 1;
        for (i, (ic, label, key, _)) in items.iter().enumerate() {
            let sel = menu_focus && i == self.tui.home_sel;
            if sel {
                g.fill(x, my, mw, 1, th.sel);
                g.set(x, my, '▌', th.accent, None);
            }
            g.set(x + 2, my, ic.chars().next().unwrap_or(' '), if sel { th.accent } else { th.dim }, None);
            g.put(x + 5, my, label, th.fg, None, x + mw);
            g.put(x + mw - 2, my, key, th.accent2, None, x + mw);
            self.tui.hits.push((x, my, mw, Hit::Home(i)));
            my += 1;
        }
        if !recent.is_empty() && my + 3 < rows {
            my += 1;
            g.put(x + 1, my, "Recent folders", th.dim, None, x + mw);
            my += 1;
            for (j, p) in recent.iter().enumerate() {
                if my + 1 >= rows {
                    break;
                }
                let i = items.len() + j;
                let sel = menu_focus && i == self.tui.home_sel;
                if sel {
                    g.fill(x, my, mw, 1, th.sel);
                    g.set(x, my, '▌', th.accent, None);
                }
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                g.set(x + 2, my, icons::FOLDER.chars().next().unwrap_or(' '), th.accent, None);
                g.put(x + 5, my, &name, th.fg, None, x + mw - 3);
                g.put(x + mw - 2, my, &format!("{}", j + 1), th.accent2, None, x + mw);
                self.tui.hits.push((x, my, mw, Hit::Home(i)));
                my += 1;
            }
        }
        // ---- projects
        if side {
            let px = x + mw + 3;
            let title = format!(" Projects ({}) ", crate::project::list_projects_full().len());
            let fc = if menu_focus { th.border } else { th.accent };
            g.frame(px, y, pw, ph, &title, fc, if menu_focus { th.dim } else { th.accent }, th.bg);
            let ix = px + 2;
            let iw = pw - 4;
            let mut yy = y + 1;
            if self.tui.home_filtering || !self.tui.home_filter.is_empty() {
                g.fill(ix, yy, iw, 1, th.panel);
                g.set(ix + 1, yy, icons::SEARCH.chars().next().unwrap_or(' '), th.dim, None);
                let e = g.put(ix + 3, yy, &self.tui.home_filter.clone(), th.fg, None, ix + iw);
                if self.tui.home_filtering {
                    g.set(e, yy, ' ', th.bg, Some(th.accent));
                }
                yy += 2;
            }
            if projects.is_empty() {
                let msg = if self.tui.home_filter.is_empty() { "No projects yet - press p to create one." } else { "No project matches the filter." };
                g.put(ix + 1, yy, msg, th.dim, None, ix + iw);
            }
            let room = ((y + ph).saturating_sub(yy + 1) / 2).max(1);
            let top = self.tui.proj_sel.saturating_sub(room - 1);
            let current = self.workspace();
            for (j, (p, lang, t)) in projects.iter().enumerate().skip(top).take(room) {
                let sel = j == self.tui.proj_sel;
                if sel {
                    g.fill(ix, yy, iw, 2, if menu_focus { th.cursorline } else { th.sel });
                    g.set(ix, yy, '▌', th.accent, None);
                    g.set(ix, yy + 1, '▌', th.accent, None);
                }
                let tpl = crate::project::template(lang);
                let (ic, icol) = match tpl {
                    Some(t) => icons::file_icon(t.main.rsplit('/').next().unwrap_or("")),
                    None => (icons::FOLDER, th.accent),
                };
                g.set(ix + 2, yy, ic.chars().next().unwrap_or(' '), if icol == Color32::TRANSPARENT { th.fg } else { icol }, None);
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let e = g.put(ix + 4, yy, &name, th.fg, None, ix + iw - 12);
                if current.as_ref() == Some(p) {
                    g.put(e + 1, yy, "● open", th.ok, None, ix + iw - 12);
                }
                let when = crate::project::ago(*t);
                g.put(ix + iw - when.chars().count() - 1, yy, &when, th.dim, None, ix + iw);
                g.put(ix + 4, yy + 1, tpl.map(|t| t.name).unwrap_or("folder"), th.dim, None, ix + iw);
                self.tui.hits.push((ix, yy, iw, Hit::HomeProj(j)));
                self.tui.hits.push((ix, yy + 1, iw, Hit::HomeProj(j)));
                yy += 2;
            }
        }
        let hint = if self.tui.home_filtering {
            "type to filter  ·  Enter done  ·  Esc clear"
        } else if !menu_focus {
            if self.active_doc().is_some() { "W/S move · Enter open · p new · r rename · e edit · x delete · / filter · o show · Tab menu · Esc editor" } else { "W/S move · Enter open · p new · r rename · e edit · x delete · / filter · o show · Tab menu" }
        } else {
            if self.active_doc().is_some() { "W/S move · Enter open · letters jump · Tab projects · Esc back to the editor · :q quit" } else { "W/S move · Enter open · letters jump · Tab projects · :q quit" }
        };
        self.draw_hintline(g, th, hint);
    }

    fn draw_topline(&mut self, g: &mut Grid, th: &TuiTheme, what: &str) {
        let cols = g.cols;
        g.fill(0, 0, cols, 1, th.panel);
        let x = g.put(0, 0, &format!(" \u{eb2c} KAV  {what} "), th.bg, Some(th.accent), cols);
        // just the project's name, not the whole C:\... path
        let ws = self.workspace().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_else(|| "no folder".into());
        g.put(x + 1, 0, &ws, th.dim, None, cols);
        self.tui.hits.push((x, 0, cols.saturating_sub(x + 14), Hit::Drag));
    }

    /// A folder as shown in the TUI: from the project on, Linux style (`MyApp/src/game`).
    /// Folders in Projects start at the project name; others start at the open project,
    /// else they are shown with `/`.
    fn nice_path(&self, p: &Path) -> String {
        let pdir = crate::project::projects_dir();
        if p == pdir.as_path() {
            return "Projects".into();
        }
        let base = self.workspace().and_then(|w| w.parent().map(Path::to_path_buf)).filter(|b| p.starts_with(b) && p != b.as_path());
        let base = base.or_else(|| Some(pdir).filter(|b| p.starts_with(b) && p != b.as_path()));
        match base.and_then(|b| p.strip_prefix(&b).ok().map(Path::to_path_buf)) {
            Some(r) => r.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/"),
            None => p.display().to_string().replace('\\', "/"),
        }
    }

    fn draw_hintline(&mut self, g: &mut Grid, th: &TuiTheme, hint: &str) {
        let (cols, rows) = (g.cols, g.rows);
        g.fill(0, rows - 1, cols, 1, th.panel);
        if let Some((m, err)) = self.tui.msg.clone() {
            g.put(1, rows - 1, &m, if err { th.err } else { th.fg }, None, cols);
        } else if self.tui.mode == VMode::Command {
            let x = g.put(0, rows - 1, ":", th.command, None, cols);
            let e = g.put(x, rows - 1, &self.tui.cmd.clone(), th.fg, None, cols);
            g.set(e, rows - 1, ' ', th.bg, Some(th.fg));
        } else {
            g.put(1, rows - 1, hint, th.dim, None, cols);
        }
        let v = format!("v{} ", env!("CARGO_PKG_VERSION"));
        g.put(cols.saturating_sub(v.len()), rows - 1, &v, th.dim, None, cols);
    }

    // ------------------------------------------------------------------ update popup

    fn update_popup_key(&mut self, k: K) {
        use crate::update::State;
        match self.updater.state.clone() {
            State::Available(rel) => match k {
                K::Enter | K::Ch('u') | K::Ch('y') => {
                    let ctx = self.ctx.clone();
                    self.updater.start_install(&ctx);
                }
                K::Ch('s') => {
                    self.settings.set("update.skipVersion", serde_json::json!(rel.version));
                    self.updater.popup = false;
                }
                K::Esc | K::Ch('l') | K::Ch('n') | K::Ch('q') => self.updater.popup = false,
                _ => {}
            },
            State::Downloading(_) => {
                if matches!(k, K::Esc | K::Ch('q')) {
                    self.updater.popup = false;
                }
            }
            State::Ready(_) => match k {
                K::Enter | K::Ch('r') | K::Ch('y') => {
                    self.updater.popup = false;
                    self.restart_after_update();
                }
                K::Esc | K::Ch('l') | K::Ch('n') | K::Ch('q') => self.updater.popup = false,
                _ => {}
            },
            _ => self.updater.popup = false,
        }
    }

    fn draw_update_popup(&mut self, g: &mut Grid, th: &TuiTheme) {
        use crate::update::State;
        let (cols, rows) = (g.cols, g.rows);
        let mut lines: Vec<(String, Color32)> = Vec::new();
        let (title, keys) = match self.updater.state.clone() {
            State::Available(rel) => {
                lines.push((format!("You have v{}.  Download: {}", crate::update::current(), crate::update::size_text(rel.size)), th.dim));
                lines.push((String::new(), th.fg));
                // wrap the notes to the popup width
                let wrap = cols.saturating_sub(12).clamp(30, 84);
                for (l, head) in crate::update::note_lines(&rel.notes) {
                    let mut cur = String::new();
                    for word in l.split(' ') {
                        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > wrap {
                            lines.push((std::mem::take(&mut cur), if head { th.accent } else { th.fg }));
                            cur.push_str("   ");
                        }
                        if !cur.is_empty() && !cur.ends_with("   ") {
                            cur.push(' ');
                        }
                        cur.push_str(word);
                    }
                    lines.push((cur, if head { th.accent } else { th.fg }));
                }
                lines.truncate(rows.saturating_sub(10).max(6));
                lines.push((String::new(), th.fg));
                lines.push(("Settings, projects and tools stay as they are.".into(), th.dim));
                (format!(" KavIDE v{} is out ", rel.version), "Enter update now  ·  l later  ·  s skip this version")
            }
            State::Downloading(rel) => {
                let spin = ['|', '/', '-', '\\'][((self.ctx.input(|i| i.time) * 6.0) as usize) % 4];
                self.ctx.request_repaint_after(std::time::Duration::from_millis(200));
                lines.push((format!("{spin} downloading {} ... you can keep working", crate::update::size_text(rel.size)), th.warn));
                (format!(" Updating to v{} ", rel.version), "Esc hide")
            }
            State::Ready(v) => {
                lines.push((format!("KavIDE v{v} is installed."), th.ok));
                lines.push(("Restart to use it. Open files come back.".into(), th.dim));
                (" Update done ".to_string(), "Enter restart now  ·  l later")
            }
            State::Failed(e) => {
                lines.push((e, th.err));
                lines.push(("KavIDE still works as before.".into(), th.dim));
                (" Update failed ".to_string(), "any key: close")
            }
            _ => return,
        };
        let w = lines.iter().map(|(l, _)| l.chars().count()).max().unwrap_or(0).max(keys.chars().count()).max(40).min(cols.saturating_sub(4)) + 4;
        let h = lines.len() + 4;
        let x = cols.saturating_sub(w) / 2;
        let y = rows.saturating_sub(h) / 3;
        g.fill(x, y, w, h, th.panel);
        g.frame(x, y, w, h, &title, th.accent, th.accent, th.panel);
        for (i, (l, c)) in lines.iter().enumerate() {
            g.put(x + 2, y + 1 + i, l, *c, None, x + w - 2);
        }
        g.put(x + 2, y + h - 2, keys, th.accent2, None, x + w - 2);
    }

    // ------------------------------------------------------------------ tools screen

    fn tui_open_tools(&mut self) {
        self.tools_ui.refresh();
        if !self.tools_ui.checked {
            let ctx = self.ctx.clone();
            self.tools_ui.start_check(&ctx);
        }
        self.tui.screen = Screen::Tools;
        self.tui.mode = VMode::Normal;
    }

    fn tools_key(&mut self, k: K) {
        use crate::tools::{Found, TOOLS};
        let n = TOOLS.len();
        let cur = self.tools_ui.cursor.min(n - 1);
        let running = self.tools_running();
        if let Some(id) = self.tools_ui.confirm_remove {
            // "Uninstall X? y/n"
            if matches!(k, K::Ch('y') | K::Ch('Y') | K::Ch('j') | K::Ch('J')) {
                self.uninstall_tool(id);
            }
            self.tools_ui.confirm_remove = None;
            return;
        }
        match k {
            K::Up | K::Ch('k') | K::Ch('w') => self.tools_ui.cursor = (cur + n - 1) % n,
            K::Down | K::Ch('j') | K::Ch('s') => self.tools_ui.cursor = (cur + 1) % n,
            K::Ch(' ') | K::Ch('x') => {
                self.tools_ui.toggle(TOOLS[cur].id);
                self.tools_ui.cursor = (cur + 1).min(n - 1);
            }
            K::Ch('a') => {
                if self.tools_ui.selected.len() == n {
                    self.tools_ui.selected.clear();
                } else {
                    self.tools_ui.selected = TOOLS.iter().map(|t| t.id).collect();
                }
            }
            K::Enter | K::Ch('i') => {
                if running {
                    self.tui_msg("The installer is still running", true);
                } else {
                    let names: Vec<String> = if self.tools_ui.selected.is_empty() { vec![TOOLS[cur].id.to_string()] } else { self.tools_ui.selected.iter().map(|s| s.to_string()).collect() };
                    self.install_from_tab(names, true);
                }
            }
            K::Ch('m') => {
                let status = self.tools_ui.status(&self.settings.str("java.home"));
                let missing: Vec<String> = TOOLS.iter().zip(&status).filter(|(_, f)| **f == Found::Missing).map(|(t, _)| t.id.to_string()).collect();
                if running {
                    self.tui_msg("The installer is still running", true);
                } else if missing.is_empty() {
                    self.tui_msg("Nothing missing - everything is installed", false);
                } else {
                    self.install_from_tab(missing, false);
                }
            }
            K::Ch('r') => {
                self.tools_ui.refresh();
                let ctx = self.ctx.clone();
                self.tools_ui.start_check(&ctx);
                self.tui_msg("Looking for updates ...", false);
            }
            K::Ch('u') => {
                let ups = self.tools_ui.updates();
                if running {
                    self.tui_msg("The installer is still running", true);
                } else if ups.is_empty() {
                    self.tui_msg(if self.tools_ui.checking() { "Still looking for updates ..." } else { "Everything is up to date" }, false);
                } else {
                    let names: Vec<String> = if ups.contains(&TOOLS[cur].id) { vec![TOOLS[cur].id.to_string()] } else { ups.iter().map(|s| s.to_string()).collect() };
                    self.install_from_tab(names, true);
                }
            }
            K::Ch('d') | K::Del => {
                if matches!(crate::tools::find(&TOOLS[cur], &self.settings.str("java.home")), Found::Portable(_)) {
                    self.tools_ui.confirm_remove = Some(TOOLS[cur].id);
                } else {
                    self.tui_msg(format!("{} is not in KavIDE's folder", TOOLS[cur].name), true);
                }
            }
            K::Ch('o') => {
                if let Found::Portable(p) | Found::System(p) = crate::tools::find(&TOOLS[cur], &self.settings.str("java.home")) {
                    self.reveal_in_os(&p);
                }
            }
            K::Esc => self.tui.screen = Screen::Home,
            K::Ch('q') => {
                self.tui.screen = if self.active_doc().is_some() { Screen::Edit } else { Screen::Home };
            }
            _ => {}
        }
    }

    fn draw_tools(&mut self, g: &mut Grid, th: &TuiTheme) {
        use crate::tools::{Found, Live, TOOLS};
        let (cols, rows) = (g.cols, g.rows);
        self.draw_topline(g, th, "TOOLS");
        let status = self.tools_ui.status(&self.settings.str("java.home"));
        let running = self.tools_running();
        if running {
            self.ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
        let w = cols.saturating_sub(4).min(96);
        let x = cols.saturating_sub(w) / 2;
        let mut y = 2;
        g.put(x, y, "Java and the other languages - no admin rights, into KavIDE's own folder", th.dim, None, x + w);
        y += 2;
        let cur = self.tools_ui.cursor.min(TOOLS.len() - 1);
        let spin = ['|', '/', '-', '\\'][((self.ctx.input(|i| i.time) * 6.0) as usize) % 4];
        for (i, (t, found)) in TOOLS.iter().zip(&status).enumerate() {
            if y + 1 >= rows {
                break;
            }
            let sel = i == cur;
            if sel {
                g.fill(x, y, w, 1, th.sel);
                g.set(x, y, '▌', th.accent, None);
            }
            let checked = self.tools_ui.selected.contains(t.id);
            g.put(x + 2, y, if checked { "[x]" } else { "[ ]" }, if checked { th.accent } else { th.dim }, None, x + w);
            g.put(x + 6, y, t.name, th.fg, None, x + w);
            let ver = self.tools_ui.versions.get(t.id).cloned().unwrap_or_default();
            let portable = matches!(found, Found::Portable(_));
            let info = match ver.have().filter(|_| portable) {
                Some(v) => format!("{}  v{v}", t.what),
                None => format!("{}  ~{}", t.what, crate::tools::size_text(t.mb)),
            };
            let live = self.tools_live.get(t.id).cloned();
            let upd = if portable { ver.update() } else { None };
            let (txt, col) = match (&live, found) {
                _ if self.tools_ui.removing.contains(t.id) => (format!("{spin} removing"), th.warn),
                (Some(Live::Installing), _) if running => (format!("{spin} installing"), th.warn),
                (_, Found::Portable(_)) if upd.is_some() => (format!("↑ v{}", upd.clone().unwrap_or_default()), th.warn),
                (Some(Live::Failed(_)), Found::Missing) => ("✗ failed".to_string(), th.err),
                (_, Found::Portable(_)) => ("✓ installed".to_string(), th.ok),
                (_, Found::System(_)) => ("● on this PC".to_string(), th.accent2),
                (_, Found::Missing) => ("· not installed".to_string(), th.dim),
            };
            let sx = (x + w).saturating_sub(16);
            g.put(x + 22, y, &info, th.dim, None, sx.saturating_sub(1));
            g.put(sx, y, &txt, col, None, x + w);
            self.tui.hits.push((x, y, w, Hit::Tool(i)));
            y += 1;
        }
        // installer output
        let log = self.tools_log(rows.saturating_sub(y + 4).min(12));
        if (running || !log.is_empty()) && y + 4 < rows {
            y += 1;
            let h = (log.len() + 2).max(3).min(rows.saturating_sub(y + 1));
            let title = if running { " Installing ... " } else { " Installer output " };
            g.frame(x, y, w, h, title, th.border, if running { th.warn } else { th.dim }, th.bg);
            for (j, l) in log.iter().enumerate().take(h.saturating_sub(2)) {
                let c = if l.contains(" OK ") || l.starts_with("Done") { th.ok } else if l.contains("FAIL") || l.contains("failed") { th.err } else if l.contains("installing") { th.warn } else { th.dim };
                g.put(x + 2, y + 1 + j, l, c, None, x + w - 2);
            }
        }
        let sel_n = self.tools_ui.selected.len();
        let ups = self.tools_ui.updates().len();
        let upd = if ups > 0 { format!("u update ({ups})  ·  ") } else { String::new() };
        let hint = if let Some(id) = self.tools_ui.confirm_remove {
            format!("Uninstall {}? Its folder is deleted.  y = yes, any other key = no", crate::tools::def(id).map(|t| t.name).unwrap_or(""))
        } else if sel_n > 0 {
            format!("Space select  ·  Enter install {sel_n} selected  ·  {upd}m all missing  ·  d uninstall  ·  r check updates  ·  Esc menu")
        } else {
            format!("Space select  ·  Enter install  ·  {upd}m all missing  ·  d uninstall  ·  r check updates  ·  Esc menu")
        };
        if self.tools_ui.confirm_remove.is_some() {
            self.tui.msg = None;
        }
        self.draw_hintline(g, th, &hint);
        if self.tools_ui.checking() {
            let t = "looking for updates ...";
            g.put((x + w).saturating_sub(t.len()), 2, t, th.dim, None, x + w);
        }
    }

    // ------------------------------------------------------------------ files (explorer menu)

    fn tui_open_files(&mut self, dir: Option<PathBuf>) {
        let dir = dir
            .or_else(|| self.active_doc().and_then(|d| d.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf))))
            .or_else(|| self.workspace())
            .or_else(|| std::env::var("USERPROFILE").ok().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        let select = self.active_doc().and_then(|d| d.path.clone());
        self.load_dir(dir, select.as_deref());
        self.tui.screen = Screen::Files;
        self.tui.mode = VMode::Normal;
    }

    fn load_dir(&mut self, dir: PathBuf, select: Option<&Path>) {
        let mut entries: Vec<(String, bool, PathBuf)> = Vec::new();
        if let Some(parent) = dir.parent() {
            entries.push(("..".into(), true, parent.to_path_buf()));
        }
        let exclude = self.settings.list("files.exclude");
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut v: Vec<(String, bool, PathBuf)> = rd
                .flatten()
                .map(|e| {
                    let p = e.path();
                    let is_dir = p.is_dir();
                    (e.file_name().to_string_lossy().to_string(), is_dir, p)
                })
                .filter(|(n, _, _)| !exclude.iter().any(|x| x == n || (x.starts_with("*.") && n.ends_with(&x[1..]))))
                .collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            entries.extend(v);
        }
        let sel = select.and_then(|s| entries.iter().skip(1).position(|e| e.2 == s).map(|i| i + 1)).unwrap_or(if entries.len() > 1 { 1 } else { 0 });
        self.tui.files = FileList { dir, entries, sel, scroll: 0, filter: String::new(), filtering: false, loaded: true, ..Default::default() };
        self.tui.preview = None;
    }

    fn visible_files(&self) -> Vec<usize> {
        let f = self.tui.filter_lower();
        (0..self.tui.files.entries.len()).filter(|i| f.is_empty() || self.tui.files.entries[*i].0.to_lowercase().contains(&f)).collect()
    }

    fn files_key(&mut self, k: K) {
        if self.tui.mode == VMode::Command {
            self.cmdline_key(k);
            return;
        }
        if self.tui.files.outline_focus && !self.tui.files.outline.is_empty() {
            let n = self.tui.files.outline.len();
            let sel = &mut self.tui.files.outline_sel;
            match k {
                K::Ch('w') | K::Ch('W') | K::Up | K::Ch('k') => *sel = (*sel + n - 1) % n,
                K::Ch('s') | K::Ch('S') | K::Down | K::Ch('j') => *sel = (*sel + 1) % n,
                K::Ch(' ') | K::Ch('e') | K::Ch('E') | K::Enter | K::Ch('d') | K::Ch('D') | K::Right | K::Ch('l') => {
                    let line = self.tui.files.outline[*sel].4;
                    if let Some(p) = self.tui.files.outline_for.clone() {
                        self.tui_open_at_line(&p, line);
                    }
                }
                K::Tab | K::Esc | K::Ch('a') | K::Ch('A') | K::Left | K::Ch('h') => self.tui.files.outline_focus = false,
                K::Ch(':') => {
                    self.tui.mode = VMode::Command;
                    self.tui.cmd.clear();
                }
                _ => {}
            }
            return;
        }
        if self.tui.files.filtering {
            match k {
                K::Esc => {
                    self.tui.files.filtering = false;
                    self.tui.files.filter.clear();
                }
                K::Enter => {
                    self.tui.files.filtering = false;
                    let vis = self.visible_files();
                    if let Some(i) = vis.first() {
                        self.tui.files.sel = *i;
                        self.files_activate();
                    }
                }
                K::Bs => {
                    self.tui.files.filter.pop();
                }
                K::Ch(c) => self.tui.files.filter.push(c),
                K::Up | K::Down => self.tui.files.filtering = false,
                _ => {}
            }
            let vis = self.visible_files();
            if !vis.contains(&self.tui.files.sel) {
                if let Some(i) = vis.first() {
                    self.tui.files.sel = *i;
                }
            }
            return;
        }
        let vis = self.visible_files();
        let pos = vis.iter().position(|i| *i == self.tui.files.sel).unwrap_or(0);
        match k {
            K::Ch('w') | K::Ch('W') | K::Up | K::Ch('k') => {
                if !vis.is_empty() {
                    self.tui.files.sel = vis[(pos + vis.len() - 1) % vis.len()];
                }
            }
            K::Ch('s') | K::Ch('S') | K::Down | K::Ch('j') => {
                if !vis.is_empty() {
                    self.tui.files.sel = vis[(pos + 1) % vis.len()];
                }
            }
            K::PgDn => self.tui.files.sel = vis.get((pos + 10).min(vis.len().saturating_sub(1))).copied().unwrap_or(0),
            K::PgUp => self.tui.files.sel = vis.get(pos.saturating_sub(10)).copied().unwrap_or(0),
            K::Ch('a') | K::Ch('A') | K::Left | K::Ch('h') | K::Bs => {
                let cur = self.tui.files.dir.clone();
                if let Some(p) = cur.parent() {
                    self.load_dir(p.to_path_buf(), Some(&cur));
                }
            }
            K::Ch('d') | K::Ch('D') | K::Right | K::Ch('l') | K::Ch(' ') | K::Ch('e') | K::Ch('E') | K::Enter => self.files_activate(),
            K::Ch('/') => {
                self.tui.files.filtering = true;
                self.tui.files.filter.clear();
            }
            K::Ch('n') => self.open_prompt(PromptKind::NewFile),
            K::Ch('N') => self.open_prompt(PromptKind::NewFolder),
            K::Del => self.files_delete(),
            K::Ch('c') => {
                if let Some((name, _, p)) = self.tui.files.entries.get(self.tui.files.sel).cloned() {
                    if name != ".." {
                        if let Some(to) = self.duplicate_path(&p) {
                            let dir = self.tui.files.dir.clone();
                            self.load_dir(dir, Some(&to));
                            let n = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            self.tui_msg(format!("Duplicated as {n}  ·  F2 renames it"), false);
                        }
                    }
                }
            }
            K::F(2) | K::Ch('r') => {
                if let Some((name, _, p)) = self.tui.files.entries.get(self.tui.files.sel).cloned() {
                    if name != ".." {
                        self.open_prompt(PromptKind::Rename(p));
                    }
                }
            }
            K::Ch('o') => {
                let dir = self.tui.files.dir.clone();
                self.open_folder(&dir);
                let shown = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                self.tui_msg(format!("Project folder: {shown}"), false);
            }
            K::Ch('.') => {
                let dir = self.tui.files.dir.clone();
                self.load_dir(dir, None);
            }
            K::Ch(':') => {
                self.tui.mode = VMode::Command;
                self.tui.cmd.clear();
            }
            K::Ch('q') => self.tui.screen = Screen::Home,
            K::Tab => {
                if !self.tui.files.outline.is_empty() {
                    self.tui.files.outline_focus = true;
                }
            }
            K::Esc => self.tui.screen = Screen::Home,
            _ => {}
        }
    }

    // ------------------------------------------------------------------ file name popup (n / N / F2)

    fn open_prompt(&mut self, kind: PromptKind) {
        let dir = self.tui.files.dir.clone();
        let (text, sel) = match &kind {
            PromptKind::Rename(p) => {
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                // like VS Code: the name without the extension is selected
                let stem = match name.rfind('.') {
                    Some(i) if i > 0 && !p.is_dir() => name[..i].chars().count(),
                    _ => name.chars().count(),
                };
                (name, Some(stem))
            }
            _ => (String::new(), None),
        };
        let cur = sel.unwrap_or(0);
        self.tui.prompt = Some(FilePrompt { kind, dir, text, cur, sel });
    }

    fn prompt_key(&mut self, k: K) {
        if matches!(self.tui.prompt.as_ref().map(|p| &p.kind), Some(PromptKind::Delete(_))) {
            match k {
                K::Enter | K::Ch('y') | K::Ch('Y') | K::Ch('j') | K::Ch('J') | K::Del => self.commit_prompt(),
                K::Esc | K::Ch('n') | K::Ch('N') | K::Ch('q') => self.tui.prompt = None,
                _ => {}
            }
            return;
        }
        let Some(pr) = self.tui.prompt.as_mut() else { return };
        let mut cs: Vec<char> = pr.text.chars().collect();
        // typing replaces the selected part (the name without extension when renaming)
        let replace_sel = |cs: &mut Vec<char>, pr: &mut FilePrompt| {
            if let Some(n) = pr.sel.take() {
                cs.drain(..n.min(cs.len()));
                pr.cur = 0;
            }
        };
        match k {
            K::Esc => {
                self.tui.prompt = None;
                return;
            }
            K::Enter => {
                self.commit_prompt();
                return;
            }
            K::Ch(c) => {
                replace_sel(&mut cs, pr);
                cs.insert(pr.cur.min(cs.len()), c);
                pr.cur += 1;
            }
            K::Bs => {
                if pr.sel.is_some() {
                    replace_sel(&mut cs, pr);
                } else if pr.cur > 0 {
                    pr.cur -= 1;
                    cs.remove(pr.cur);
                }
            }
            K::Ctrl('⌫') => {
                if pr.sel.is_some() {
                    replace_sel(&mut cs, pr);
                } else {
                    let e = pr.cur;
                    let s = word_left_vsc(&cs, e);
                    cs.drain(s..e);
                    pr.cur = s;
                }
            }
            K::Del => {
                if pr.sel.is_some() {
                    replace_sel(&mut cs, pr);
                } else if pr.cur < cs.len() {
                    cs.remove(pr.cur);
                }
            }
            K::Left | K::Mv('h', ..) => {
                pr.cur = if pr.sel.take().is_some() { 0 } else { pr.cur.saturating_sub(1) };
            }
            K::Right | K::Mv('l', ..) => {
                pr.cur = match pr.sel.take() {
                    Some(n) => n,
                    None => (pr.cur + 1).min(cs.len()),
                };
            }
            K::Home | K::Mv('0', ..) => {
                pr.sel = None;
                pr.cur = 0;
            }
            K::End | K::Mv('$', ..) => {
                pr.sel = None;
                pr.cur = cs.len();
            }
            K::Ctrl('a') => {
                pr.sel = Some(cs.len());
                pr.cur = cs.len();
            }
            _ => {}
        }
        pr.text = cs.into_iter().collect();
    }

    fn prompt_paste(&mut self, t: &str) {
        let line = t.lines().next().unwrap_or("").to_string();
        for c in line.chars() {
            self.prompt_key(K::Ch(c));
        }
    }

    fn prompt_problem(&self) -> Option<String> {
        let pr = self.tui.prompt.as_ref()?;
        let own = match &pr.kind {
            PromptKind::Rename(p) => Some(p.as_path()),
            PromptKind::Delete(_) => return None,
            _ => None,
        };
        crate::fileops::name_problem(&pr.dir, &pr.text, own)
    }

    fn commit_prompt(&mut self) {
        if let Some(e) = self.prompt_problem() {
            self.tui_msg(e, true);
            return;
        }
        let Some(pr) = self.tui.prompt.take() else { return };
        let name = pr.text.trim().to_string();
        let target = pr.dir.join(&name);
        // first part of the name: what shows up in the current folder ("pkg/A.java" → "pkg")
        let first = name.split(['/', '\\']).next().map(|f| pr.dir.join(f)).unwrap_or_else(|| target.clone());
        match pr.kind {
            PromptKind::Delete(p) => self.files_delete_now(&p),
            PromptKind::NewFolder => match std::fs::create_dir_all(&target) {
                Ok(_) => {
                    self.explorer.refresh();
                    self.load_dir(pr.dir.clone(), Some(&first));
                    self.tui_msg(format!("Created folder {name}"), false);
                }
                Err(e) => self.tui_msg(format!("Could not create '{name}': {e}"), true),
            },
            PromptKind::NewFile => {
                if let Some(par) = target.parent() {
                    let _ = std::fs::create_dir_all(par);
                }
                let java = target.extension().map(|e| e == "java").unwrap_or(false);
                if java {
                    // like the GUI: an empty .java file gets a class skeleton
                    let stem = target.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    let par = target.parent().map(Path::to_path_buf).unwrap_or_else(|| pr.dir.clone());
                    self.create_java_class(&par, &stem);
                } else if let Err(e) = std::fs::write(&target, "") {
                    self.tui_msg(format!("Could not create '{name}': {e}"), true);
                    return;
                }
                self.explorer.refresh();
                self.load_dir(pr.dir.clone(), Some(&first));
                if target.exists() {
                    self.tui_open_path(&target);
                }
            }
            PromptKind::Rename(from) => {
                if from == target {
                    return;
                }
                match self.rename_path(&from, &target) {
                    Ok(_) => {
                        self.save_session();
                        self.load_dir(pr.dir.clone(), Some(&first));
                        self.tui.files.outline_for = None;
                        self.tui_msg(format!("Renamed to {name}"), false);
                    }
                    Err(e) => self.tui_msg(e, true),
                }
            }
        }
    }

    /// Del in the files list: ask first (setting explorer.confirmDelete), then recycle bin.
    fn files_delete(&mut self) {
        let Some((name, _, p)) = self.tui.files.entries.get(self.tui.files.sel).cloned() else { return };
        if name == ".." {
            return;
        }
        if self.settings.bool("explorer.confirmDelete") {
            let dir = self.tui.files.dir.clone();
            self.tui.prompt = Some(FilePrompt { kind: PromptKind::Delete(p), dir, text: name, cur: 0, sel: None });
        } else {
            self.files_delete_now(&p);
        }
    }

    fn files_delete_now(&mut self, p: &Path) {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let sel = self.tui.files.sel;
        if let Some(e) = self.delete_path(p) {
            self.tui_msg(e, true);
            return;
        }
        let _ = &name;
        let dir = self.tui.files.dir.clone();
        self.load_dir(dir, None);
        let n = self.tui.files.entries.len();
        self.tui.files.sel = sel.min(n.saturating_sub(1));
        self.tui.files.outline_for = None;
        self.tui_msg(format!("Moved {name} to the recycle bin"), false);
    }

    /// Ctrl+C / Ctrl+X in the files list.
    fn files_clip(&mut self, cut: bool) {
        let Some((name, _, p)) = self.tui.files.entries.get(self.tui.files.sel).cloned() else { return };
        if name == ".." {
            return;
        }
        self.clip_files(vec![p], cut);
        let what = if cut { "Cut" } else { "Copied" };
        self.tui_msg(format!("{what} {name}  ·  Ctrl+V pastes it into the folder shown"), false);
    }

    /// Ctrl+V in the files list: into the folder that is shown.
    fn files_paste(&mut self) {
        if self.file_clip.is_none() {
            self.tui_msg("Nothing to paste: copy a file with Ctrl+C first", true);
            return;
        }
        let dir = self.tui.files.dir.clone();
        let made = self.paste_files(&dir);
        if let Some(last) = made.last().cloned() {
            self.load_dir(dir, Some(&last));
            let n = made.len();
            let name = last.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            self.tui_msg(if n == 1 { format!("Pasted {name}") } else { format!("Pasted {n} items") }, false);
        }
    }

    fn draw_delete_confirm(&mut self, g: &mut Grid, th: &TuiTheme, p: &Path, name: &str) {
        let w = 56.min(g.cols.saturating_sub(4)).max(24);
        let h = 8;
        let x = (g.cols - w) / 2;
        let y = g.rows.saturating_sub(h) / 3;
        g.fill(x + 1, y + 1, w, h, th.bg);
        g.frame(x, y, w, h, " Delete ", th.err, th.err, th.panel);
        let inner = x + w - 2;
        let is_dir = p.is_dir();
        let (ic, icol) = if is_dir {
            (icons::FOLDER, th.accent)
        } else {
            let (i, c) = icons::file_icon(name);
            (i, if c == Color32::TRANSPARENT { th.dim } else { c })
        };
        let e = g.put(x + 3, y + 2, "Delete ", th.fg, None, inner);
        g.set(e, y + 2, ic.chars().next().unwrap_or(' '), icol, None);
        let e = g.put(e + 2, y + 2, name, th.fg, None, inner);
        g.put(e, y + 2, if is_dir { " and its contents?" } else { "?" }, th.fg, None, inner);
        g.put(x + 3, y + 4, "It goes to the recycle bin (restorable).", th.dim, None, inner);
        let foot = " Enter/y delete · Esc/n cancel ";
        let fl = foot.chars().count();
        g.put(x + w.saturating_sub(fl + 2), y + h - 1, foot, th.dim, None, x + w - 1);
    }

    fn draw_prompt(&mut self, g: &mut Grid, th: &TuiTheme) {
        let Some(pr) = self.tui.prompt.as_ref() else { return };
        let problem = self.prompt_problem();
        let (title, verb) = match &pr.kind {
            PromptKind::NewFile => (" New File ", "create"),
            PromptKind::NewFolder => (" New Folder ", "create"),
            PromptKind::Rename(_) => (" Rename ", "rename"),
            PromptKind::Delete(p) => {
                let p = p.clone();
                let name = pr.text.clone();
                self.draw_delete_confirm(g, th, &p, &name);
                return;
            }
        };
        let w = 64.min(g.cols.saturating_sub(4)).max(24);
        let h = 9;
        let x = (g.cols - w) / 2;
        let y = g.rows.saturating_sub(h) / 3;
        // shadow + box
        g.fill(x + 1, y + 1, w, h, th.bg);
        g.frame(x, y, w, h, title, th.accent, th.accent, th.panel);
        let inner = x + w - 2;
        let mut dir = self.nice_path(&pr.dir.clone());
        let room = w.saturating_sub(10);
        if dir.chars().count() > room {
            let skip = dir.chars().count() - room + 1;
            dir = format!("…{}", dir.chars().skip(skip).collect::<String>());
        }
        let e = g.put(x + 3, y + 2, "in ", th.dim, None, inner);
        g.set(e, y + 2, icons::FOLDER.chars().next().unwrap_or(' '), th.accent, None);
        g.put(e + 2, y + 2, &dir, th.fg, None, inner);
        // input field
        let fx = x + 3;
        let fw = w - 6;
        let field_bg = th.bg;
        g.fill(fx, y + 4, fw, 1, field_bg);
        let icon = match &pr.kind {
            PromptKind::NewFolder => (icons::FOLDER, th.accent),
            PromptKind::Rename(p) if p.is_dir() => (icons::FOLDER, th.accent),
            _ => {
                let (i, c) = icons::file_icon(if pr.text.is_empty() { "x.txt" } else { &pr.text });
                (i, if c == Color32::TRANSPARENT { th.dim } else { c })
            }
        };
        g.set(fx + 1, y + 4, icon.0.chars().next().unwrap_or(' '), icon.1, Some(field_bg));
        let tx = fx + 3;
        let tw = fw.saturating_sub(4);
        let cs: Vec<char> = pr.text.chars().collect();
        let first = pr.cur.saturating_sub(tw.saturating_sub(1));
        for (j, c) in cs.iter().enumerate().skip(first).take(tw) {
            let selected = pr.sel.map(|n| j < n).unwrap_or(false);
            g.set(tx + j - first, y + 4, *c, th.fg, Some(if selected { th.sel } else { field_bg }));
        }
        if cs.is_empty() {
            let ph = match &pr.kind {
                PromptKind::NewFolder => "folder name",
                _ => "file name, e.g. Main.java or util/Helper.java",
            };
            g.put(tx + 1, y + 4, ph, th.dim, Some(field_bg), fx + fw);
        }
        // block cursor
        let cx = tx + pr.cur - first;
        if cx < fx + fw {
            let ch = cs.get(pr.cur).copied().unwrap_or(' ');
            g.set(cx, y + 4, ch, th.bg, Some(th.accent));
        }
        // field underline: accent, red on a problem
        let line_col = if problem.is_some() && !pr.text.is_empty() { th.err } else { th.accent };
        for xx in fx..fx + fw {
            g.set(xx, y + 5, '─', line_col, None);
        }
        if let Some(p) = problem.filter(|_| !pr.text.is_empty()) {
            g.put(fx, y + 6, &p, th.err, None, inner);
        } else if matches!(pr.kind, PromptKind::NewFile) && pr.text.ends_with(".java") {
            g.put(fx, y + 6, "a class skeleton is filled in", th.dim, None, inner);
        }
        let foot = format!(" Enter {verb} · Esc cancel ");
        let fl = foot.chars().count();
        g.put(x + w.saturating_sub(fl + 2), y + h - 1, &foot, th.dim, None, x + w - 1);
    }

    // ------------------------------------------------------------------ projects (New / Open)

    fn tui_new_project(&mut self) {
        let lang = self.project_config().map(|(_, c)| c.language).unwrap_or_else(|| "java".into());
        let sel = crate::project::TEMPLATES.iter().position(|t| t.id == lang).unwrap_or(0);
        self.tui.newproj = Some(TuiNewProject { name: String::new(), cur: 0, field: 0, search: String::new(), sel, err: None });
    }

    fn newproj_key(&mut self, k: K) {
        let Some(np) = self.tui.newproj.as_mut() else { return };
        let shown = crate::project::search(&np.search);
        match k {
            K::Esc => {
                if np.field == 1 && !np.search.is_empty() {
                    np.search.clear();
                } else {
                    self.tui.newproj = None;
                }
                return;
            }
            K::Tab | K::STab => np.field = 1 - np.field.min(1),
            K::Down if np.field == 0 => np.field = 1,
            K::Enter => {
                let Some(lang) = shown.iter().find(|i| **i == np.sel).or(shown.first()).map(|i| crate::project::TEMPLATES[*i].id) else { return };
                let name = np.name.clone();
                if name.trim().is_empty() {
                    np.field = 0;
                    np.err = Some("Enter a project name first.".into());
                    return;
                }
                match self.create_project(&name, lang) {
                    Ok(root) => {
                        self.tui.newproj = None;
                        self.tui.files.loaded = false;
                        let src = root.join("src");
                        self.load_dir(if src.is_dir() { src } else { root.clone() }, None);
                        self.tui.screen = if self.active_doc().is_some() { Screen::Edit } else { Screen::Files };
                        self.tui.mode = VMode::Normal;
                        let hint = match crate::project::template(lang).and_then(crate::project::missing_tool) {
                            Some(m) => (format!("Created Projects\\{}. {m}", name.trim()), true),
                            None => (format!("Created Projects\\{}  ·  Alt+R runs it  ·  Ctrl+E files", name.trim()), false),
                        };
                        self.tui_msg(hint.0, hint.1);
                    }
                    Err(e) => {
                        if let Some(np) = self.tui.newproj.as_mut() {
                            np.err = Some(e);
                            np.field = 0;
                        }
                    }
                }
                return;
            }
            _ if np.field == 0 => {
                if edit_text(&mut np.name, &mut np.cur, k) {
                    np.err = None;
                }
            }
            _ => {
                // language list: typing searches, arrows choose
                let pos = shown.iter().position(|i| *i == np.sel);
                match k {
                    K::Ch(c) => np.search.push(c),
                    K::Bs => {
                        np.search.pop();
                    }
                    K::Down if !shown.is_empty() => np.sel = shown[pos.map(|p| (p + 1) % shown.len()).unwrap_or(0)],
                    K::Up if !shown.is_empty() => {
                        if pos == Some(0) {
                            np.field = 0;
                        } else {
                            np.sel = shown[pos.map(|p| (p + shown.len() - 1) % shown.len()).unwrap_or(0)];
                        }
                    }
                    _ => {}
                }
                let shown = crate::project::search(&np.search);
                if !shown.contains(&np.sel) {
                    if let Some(f) = shown.first() {
                        np.sel = *f;
                    }
                }
            }
        }
    }

    fn draw_newproj(&mut self, g: &mut Grid, th: &TuiTheme) {
        let Some(np) = self.tui.newproj.as_ref() else { return };
        let templates = crate::project::TEMPLATES;
        let shown = crate::project::search(&np.search);
        let rows = 8.min(g.rows.saturating_sub(18)).max(3);
        let w = 70.min(g.cols.saturating_sub(4)).max(40);
        let h = rows + 12;
        let x = (g.cols - w) / 2;
        let y = g.rows.saturating_sub(h) / 3;
        g.fill(x + 1, y + 1, w, h, th.bg);
        g.frame(x, y, w, h, " New Project ", th.accent, th.accent, th.panel);
        let inner = x + w - 2;
        let fx = x + 3;
        let fw = w - 6;
        // name
        g.put(fx, y + 2, "Name", if np.field == 0 { th.accent } else { th.dim }, None, inner);
        draw_field(g, th, fx, y + 3, fw, &np.name, np.cur, np.field == 0, "MyApp");
        // language: search line + list
        let ly = y + 5;
        g.put(fx, ly, "Language", if np.field == 1 { th.accent } else { th.dim }, None, inner);
        g.fill(fx, ly + 1, fw, 1, th.bg);
        g.set(fx + 1, ly + 1, icons::SEARCH.chars().next().unwrap_or(' '), th.dim, Some(th.bg));
        if np.search.is_empty() {
            if np.field == 1 {
                g.put(fx + 3, ly + 1, "type to search", th.dim, Some(th.bg), fx + fw);
            } else {
                g.put(fx + 3, ly + 1, templates[np.sel].name, th.fg, Some(th.bg), fx + fw);
            }
        } else {
            let e = g.put(fx + 3, ly + 1, &np.search, th.fg, Some(th.bg), fx + fw);
            if np.field == 1 {
                g.set(e, ly + 1, ' ', th.bg, Some(th.accent));
            }
        }
        let pos = shown.iter().position(|i| *i == np.sel).unwrap_or(0);
        let top = pos.saturating_sub(rows - 1);
        for (j, i) in shown.iter().enumerate().skip(top).take(rows) {
            let t = &templates[*i];
            let yy = ly + 2 + j - top;
            if *i == np.sel {
                g.fill(fx, yy, fw, 1, if np.field == 1 { th.sel } else { th.cursorline });
                g.set(fx, yy, '▌', th.accent, None);
            }
            let (ic, icol) = icons::file_icon(t.main.rsplit('/').next().unwrap_or(""));
            g.set(fx + 2, yy, ic.chars().next().unwrap_or(' '), if icol == Color32::TRANSPARENT { th.fg } else { icol }, None);
            g.put(fx + 4, yy, t.name, th.fg, None, fx + fw - 12);
            let (st, sc) = if t.tool.is_empty() {
                ("built in".to_string(), th.dim)
            } else if crate::project::which(t.tool).is_some() {
                (format!("✓ {}", t.tool), th.ok)
            } else {
                (format!("needs {}", t.tool), th.warn)
            };
            let sl = st.chars().count();
            g.put(fx + fw - sl - 1, yy, &st, sc, None, fx + fw);
        }
        if shown.is_empty() {
            g.put(fx + 2, ly + 2, "no language matches", th.dim, None, inner);
        }
        // where it goes
        let by = ly + 2 + rows + 1;
        let shown_name = if np.name.trim().is_empty() { "<name>".to_string() } else { np.name.trim().to_string() };
        let e = g.put(fx, by, "→ ", th.dim, None, inner);
        g.set(e, by, icons::FOLDER.chars().next().unwrap_or(' '), th.accent, None);
        g.put(e + 2, by, &format!("Projects\\{shown_name}"), th.dim, None, inner);
        let problem = if np.name.trim().is_empty() { None } else { crate::project::name_problem(&np.name) };
        if let Some(e) = np.err.as_ref().or(problem.as_ref()) {
            g.put(fx, by + 1, e, th.err, None, inner);
        } else if let Some(m) = shown.iter().find(|i| **i == np.sel).and_then(|i| crate::project::missing_tool(&templates[*i])) {
            g.put(fx, by + 1, &m, th.warn, None, inner);
        }
        let foot = " Tab next field · Enter create · Esc cancel ";
        let fl = foot.chars().count();
        g.put(x + w.saturating_sub(fl + 2), y + h - 1, foot, th.dim, None, x + w - 1);
    }

    // ---- edit / rename / delete a project

    fn tui_edit_project(&mut self, root: &Path, rename: bool) {
        self.ask_edit_project(root, rename);
        if let Some(d) = self.edit_project.take() {
            let field = if rename || !d.has_lang { 0 } else { 2 };
            let cur = if field == 0 { d.name.chars().count() } else { d.build.chars().count() };
            self.tui.projedit = Some((d, field, cur));
        }
    }

    fn projedit_key(&mut self, k: K) {
        let Some((d, field, cur)) = self.tui.projedit.as_mut() else { return };
        // java: build / run are built in (not editable), like in the GUI
        let java = crate::project::TEMPLATES[d.lang].id == "java";
        let nfields = if !d.has_lang { 1 } else if java { 2 } else { 5 };
        if *field >= nfields {
            *field = 0;
        }
        let len_of = |d: &ProjectEditDlg, f: u8| match f {
            0 => d.name.chars().count(),
            2 => d.build.chars().count(),
            3 => d.run.chars().count(),
            _ => 0,
        };
        match k {
            K::Esc => {
                self.tui.projedit = None;
            }
            K::Tab | K::Down => {
                *field = (*field + 1) % nfields;
                *cur = len_of(d, *field);
            }
            K::STab | K::Up => {
                *field = (*field + nfields - 1) % nfields;
                *cur = len_of(d, *field);
            }
            K::Enter => {
                let (d, _, _) = self.tui.projedit.take().unwrap();
                match self.apply_project_edit(&d) {
                    Ok(to) => {
                        self.tui.files.loaded = false;
                        self.tui_msg(format!("Project '{}' saved", to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()), false);
                    }
                    Err(e) => {
                        let mut d = d;
                        d.error = Some(e);
                        let n = d.name.chars().count();
                        self.tui.projedit = Some((d, 0, n));
                    }
                }
            }
            _ => match *field {
                0 => {
                    edit_text(&mut d.name, cur, k);
                    d.error = None;
                }
                1 => {
                    let n = crate::project::TEMPLATES.len();
                    match k {
                        K::Right | K::Ch(' ') | K::Ch('l') => d.lang = (d.lang + 1) % n,
                        K::Left | K::Ch('h') => d.lang = (d.lang + n - 1) % n,
                        _ => {}
                    }
                }
                2 => {
                    edit_text(&mut d.build, cur, k);
                }
                3 => {
                    edit_text(&mut d.run, cur, k);
                }
                _ => {
                    if matches!(k, K::Ch(' ') | K::Ch('x') | K::Left | K::Right) {
                        d.run_builds = !d.run_builds;
                    }
                }
            },
        }
    }

    fn draw_projedit(&mut self, g: &mut Grid, th: &TuiTheme) {
        let Some((d, field, cur)) = self.tui.projedit.as_ref() else { return };
        let w = 72.min(g.cols.saturating_sub(4)).max(40);
        let java = crate::project::TEMPLATES[d.lang].id == "java";
        let h = if !d.has_lang { 8 } else if java { 13 } else { 18 };
        let x = (g.cols - w) / 2;
        let y = g.rows.saturating_sub(h) / 3;
        g.fill(x + 1, y + 1, w, h, th.bg);
        g.frame(x, y, w, h, " Edit Project ", th.accent, th.accent, th.panel);
        let fx = x + 3;
        let fw = w - 6;
        let inner = x + w - 2;
        g.put(fx, y + 1, &d.root.display().to_string(), th.dim, None, inner);
        let lab = |f: u8| if *field == f { th.accent } else { th.dim };
        g.put(fx, y + 2, "Name (renames the folder)", lab(0), None, inner);
        draw_field(g, th, fx, y + 3, fw, &d.name, *cur, *field == 0, "");
        let mut yy = y + 5;
        if d.has_lang {
            g.put(fx, yy, "Language", lab(1), None, inner);
            g.fill(fx, yy + 1, fw, 1, if *field == 1 { th.sel } else { th.bg });
            let t = &crate::project::TEMPLATES[d.lang];
            let (ic, icol) = icons::file_icon(t.main.rsplit('/').next().unwrap_or(""));
            g.put(fx + 1, yy + 1, "◀", th.dim, None, inner);
            g.set(fx + 3, yy + 1, ic.chars().next().unwrap_or(' '), if icol == Color32::TRANSPARENT { th.fg } else { icol }, None);
            let e = g.put(fx + 5, yy + 1, t.name, th.fg, None, inner);
            g.put(e + 1, yy + 1, "▶", th.dim, None, inner);
            yy += 3;
            if t.id == "java" {
                g.put(fx, yy, "Build + run: built in (the portable JDK compiles src into", th.dim, None, inner);
                g.put(fx, yy + 1, "build/classes and runs the class with main)", th.dim, None, inner);
                yy += 3;
            } else {
                g.put(fx, yy, "Build command (Ctrl+Shift+B)", lab(2), None, inner);
                draw_field(g, th, fx, yy + 1, fw, &d.build, *cur, *field == 2, "(none)");
                yy += 3;
                g.put(fx, yy, "Run command (F5 / Alt+R)", lab(3), None, inner);
                draw_field(g, th, fx, yy + 1, fw, &d.run, *cur, *field == 3, "");
                yy += 3;
            }
            if t.id != "java" {
                if *field == 4 {
                    g.fill(fx, yy, fw, 1, th.sel);
                }
                let e = g.put(fx + 1, yy, if d.run_builds { "[x]" } else { "[ ]" }, if d.run_builds { th.ok } else { th.dim }, None, inner);
                g.put(e + 1, yy, "the run command builds by itself", if *field == 4 { th.fg } else { th.dim }, None, inner);
            }
        }
        if let Some(e) = &d.error {
            g.put(fx, y + h - 2, e, th.err, None, inner);
        } else if d.has_lang && !java {
            g.put(fx, y + h - 2, "$name  $root  $sources are replaced", th.dim, None, inner);
        }
        let foot = " Tab/↑↓ field · ←→ language · Enter save · Esc cancel ";
        let fl = foot.chars().count();
        g.put(x + w.saturating_sub(fl + 2), y + h - 1, foot, th.dim, None, x + w - 1);
    }

    fn projdel_key(&mut self, k: K) {
        match k {
            K::Enter | K::Ch('y') | K::Ch('Y') => {
                if let Some(p) = self.tui.projdel.take() {
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if self.delete_project(&p) {
                        self.tui.files.loaded = false;
                        self.tui_msg(format!("Moved project {name} to the recycle bin"), false);
                    } else {
                        let e = self.last_error.take().unwrap_or_else(|| format!("Could not delete {name}"));
                        self.tui_msg(e, true);
                    }
                }
            }
            K::Esc | K::Ch('n') | K::Ch('N') | K::Ch('q') => self.tui.projdel = None,
            _ => {}
        }
    }

    fn tui_open_project(&mut self) {
        self.tui.projpick = Some((0, String::new()));
    }

    fn projpick_items(&self) -> Vec<(String, String, Option<PathBuf>)> {
        let q = self.tui.projpick.as_ref().map(|p| p.1.to_lowercase()).unwrap_or_default();
        let mut v = vec![("+ New project...".to_string(), "create one".to_string(), None)];
        for (p, lang) in crate::project::list_projects() {
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if !q.is_empty() && !name.to_lowercase().contains(&q) {
                continue;
            }
            let l = crate::project::template(&lang).map(|t| t.name.to_string()).unwrap_or_else(|| "folder".into());
            v.push((name, l, Some(p)));
        }
        v
    }

    fn projpick_key(&mut self, k: K) {
        let items = self.projpick_items();
        let Some(pp) = self.tui.projpick.as_mut() else { return };
        let n = items.len();
        match k {
            K::Esc => self.tui.projpick = None,
            K::Up | K::Ctrl('k') => pp.0 = (pp.0 + n - 1) % n,
            K::Down | K::Tab | K::Ctrl('j') => pp.0 = (pp.0 + 1) % n,
            K::Bs => {
                pp.1.pop();
                pp.0 = 0;
            }
            K::Ch(c) => {
                pp.1.push(c);
                pp.0 = if n > 1 { 1 } else { 0 };
            }
            K::Enter => {
                let sel = pp.0.min(n.saturating_sub(1));
                self.tui.projpick = None;
                match items.get(sel).and_then(|i| i.2.clone()) {
                    Some(p) => {
                        self.open_folder(&p);
                        self.tui_open_files(Some(p.join("src").is_dir().then(|| p.join("src")).unwrap_or(p)));
                        self.tui_msg("Project opened  ·  D/Enter opens a file  ·  Alt+R runs the project", false);
                    }
                    None => self.tui_new_project(),
                }
            }
            _ => {}
        }
    }

    fn draw_projpick(&mut self, g: &mut Grid, th: &TuiTheme) {
        let Some((sel, q)) = self.tui.projpick.clone() else { return };
        let items = self.projpick_items();
        let rows = 14.min(g.rows.saturating_sub(10)).max(3);
        let w = 60.min(g.cols.saturating_sub(4)).max(30);
        let h = rows + 6;
        let x = (g.cols - w) / 2;
        let y = g.rows.saturating_sub(h) / 3;
        g.fill(x + 1, y + 1, w, h, th.bg);
        g.frame(x, y, w, h, " Open Project ", th.accent, th.accent, th.panel);
        let fx = x + 2;
        let fw = w - 4;
        g.fill(fx, y + 2, fw, 1, th.bg);
        g.set(fx + 1, y + 2, icons::SEARCH.chars().next().unwrap_or(' '), th.dim, Some(th.bg));
        if q.is_empty() {
            g.put(fx + 3, y + 2, "type to filter", th.dim, Some(th.bg), fx + fw);
        } else {
            let e = g.put(fx + 3, y + 2, &q, th.fg, Some(th.bg), fx + fw);
            g.set(e, y + 2, ' ', th.bg, Some(th.accent));
        }
        let sel = sel.min(items.len().saturating_sub(1));
        let top = sel.saturating_sub(rows - 1);
        for (j, (name, detail, p)) in items.iter().enumerate().skip(top).take(rows) {
            let yy = y + 4 + j - top;
            if j == sel {
                g.fill(fx, yy, fw, 1, th.sel);
                g.set(fx, yy, '▌', th.accent, None);
            }
            let ic = if p.is_some() { icons::FOLDER } else { icons::NEW_FOLDER };
            g.set(fx + 2, yy, ic.chars().next().unwrap_or(' '), th.accent, None);
            g.put(fx + 4, yy, name, th.fg, None, fx + fw - 2);
            let dl = detail.chars().count();
            g.put(fx + fw - dl - 1, yy, detail, th.dim, None, fx + fw);
        }
        if items.len() == 1 {
            g.put(fx + 4, y + 5, "(no projects yet)", th.dim, None, fx + fw);
        }
        let foot = " ↑↓ choose · Enter open · Esc cancel ";
        let fl = foot.chars().count();
        g.put(x + w.saturating_sub(fl + 2), y + h - 1, foot, th.dim, None, x + w - 1);
    }

    fn files_activate(&mut self) {
        let Some((_, is_dir, p)) = self.tui.files.entries.get(self.tui.files.sel).cloned() else { return };
        if is_dir {
            let from = self.tui.files.dir.clone();
            // going up selects the folder we came from, going down selects the first entry
            let up = from.starts_with(&p) && from != p;
            self.load_dir(p.clone(), if up { Some(&from) } else { None });
        } else {
            self.tui_open_path(&p);
        }
    }

    fn tui_open_at_line(&mut self, p: &Path, line: usize) {
        self.tui_open_path(p);
        let cs = self.chars();
        let i = first_non_blank(&cs, idx_of(&cs, line, 0));
        self.set_cursor_anchor(i, i);
    }

    /// Outline of the file selected in the files menu (Java only).
    fn refresh_files_outline(&mut self, p: Option<&Path>) {
        let f = &mut self.tui.files;
        if f.outline_for.as_deref() == p && (p.is_some() || f.outline.is_empty()) {
            return;
        }
        f.outline_for = p.map(Path::to_path_buf);
        f.outline_sel = 0;
        f.outline.clear();
        if let Some(p) = p {
            if crate::highlight::detect(p).id == "java" {
                if let Ok(m) = std::fs::metadata(p) {
                    if m.len() < 400_000 {
                        if let Ok(t) = std::fs::read_to_string(p) {
                            f.outline = outline_of(&t.replace("\r\n", "\n"));
                        }
                    }
                }
            }
        }
        if f.outline.is_empty() {
            f.outline_focus = false;
        }
    }

    fn tui_open_path(&mut self, p: &Path) {
        if let Some(i) = self.open_file(p, false) {
            self.set_active(i);
            self.tui.screen = Screen::Edit;
            self.tui.mode = VMode::Normal;
            self.tui.tree_focus = false;
            if let Some(d) = self.active_doc_mut() {
                let c = d.sel.1;
                d.sel = (c, c);
            }
        }
    }

    fn draw_files(&mut self, g: &mut Grid, th: &TuiTheme) {
        let (cols, rows) = (g.cols, g.rows);
        self.draw_topline(g, th, "FILES");
        if !self.tui.files.loaded {
            self.tui_open_files(None);
        }
        let list_w = (cols * 2 / 5).clamp(28, 60).min(cols - 2);
        let top = 2;
        let h = rows.saturating_sub(top + 3);
        let dir = self.nice_path(&self.tui.files.dir.clone());
        let sel_file = self.tui.files.entries.get(self.tui.files.sel).filter(|e| !e.1).map(|e| e.2.clone());
        self.refresh_files_outline(sel_file.as_deref());
        let has_ol = !self.tui.files.outline.is_empty();
        let ofocus = has_ol && self.tui.files.outline_focus;
        let list_frame_h = if has_ol { ((h + 2) * 11 / 20).max(6) } else { h + 2 };
        let lh = list_frame_h - 2;
        g.frame(0, 1, list_w, list_frame_h, &dir, if has_ol && !ofocus { th.accent } else { th.border }, th.accent, th.bg);
        let vis = self.visible_files();
        let pos = vis.iter().position(|i| *i == self.tui.files.sel).unwrap_or(0);
        let sc = &mut self.tui.files.scroll;
        if pos < *sc {
            *sc = pos;
        }
        if pos >= *sc + lh {
            *sc = pos + 1 - lh;
        }
        let scroll = *sc;
        let open: Vec<PathBuf> = self.tabs.iter().filter_map(|t| t.path().map(Path::to_path_buf)).collect();
        for (row, i) in vis.iter().enumerate().skip(scroll).take(lh) {
            let y = top + row - scroll;
            let (name, is_dir, path) = &self.tui.files.entries[*i];
            let sel = *i == self.tui.files.sel;
            if sel {
                g.fill(1, y, list_w - 2, 1, if ofocus { th.cursorline } else { th.sel });
            }
            let (ic, icol) = if name == ".." {
                (icons::ARROW_UP, th.dim)
            } else if *is_dir {
                (icons::FOLDER, th.accent)
            } else {
                let (i, c) = icons::file_icon(name);
                (i, if c == Color32::TRANSPARENT { th.dim } else { c })
            };
            g.set(2, y, ic.chars().next().unwrap_or(' '), icol, None);
            let fg = if *is_dir { th.accent } else { th.fg };
            let e = g.put(4, y, name, fg, None, list_w - 2);
            if *is_dir && name != ".." {
                g.put(e, y, "/", th.dim, None, list_w - 2);
            }
            if open.iter().any(|o| o == path) {
                g.set(list_w - 3, y, '●', th.accent2, None);
            }
            self.tui.hits.push((1, y, list_w - 2, Hit::File(*i)));
        }
        if vis.is_empty() {
            g.put(3, top, "(empty)", th.dim, None, list_w - 1);
        }
        // outline of the selected file (Tab switches into it)
        if has_ol {
            let oy = 1 + list_frame_h;
            let oh = (h + 2).saturating_sub(list_frame_h);
            let title = if ofocus { "Outline" } else { "Outline  (Tab)" };
            g.frame(0, oy, list_w, oh, title, if ofocus { th.accent } else { th.border }, th.accent, th.bg);
            let rows_o = oh.saturating_sub(2);
            let n = self.tui.files.outline.len();
            let osel = self.tui.files.outline_sel.min(n - 1);
            let first = osel.saturating_sub(rows_o.saturating_sub(1));
            for (j, (depth, kind, name, detail, _)) in self.tui.files.outline.clone().iter().enumerate().skip(first).take(rows_o) {
                let y = oy + 1 + j - first;
                if ofocus && j == osel {
                    g.fill(1, y, list_w - 2, 1, th.sel);
                }
                let x = 2 + depth * 2;
                let ic = crate::app::symbol_icon(kind).chars().next().unwrap_or(' ');
                g.set(x, y, ic, crate::app::symbol_color(kind), None);
                let e = g.put(x + 2, y, name, th.fg, None, list_w - 2);
                g.put(e + 1, y, detail, th.dim, None, list_w - 2);
                self.tui.hits.push((1, y, list_w - 2, Hit::Outline(j)));
            }
        }
        // preview of the selected file
        let px = list_w + 1;
        let pw = cols.saturating_sub(px);
        if pw > 10 {
            let sel = self.tui.files.entries.get(self.tui.files.sel).cloned();
            let title = sel.as_ref().map(|e| e.0.clone()).unwrap_or_default();
            g.frame(px, 1, pw, h + 2, &title, th.border, th.dim, th.bg);
            if let Some((_, is_dir, p)) = sel {
                if is_dir {
                    if let Ok(rd) = std::fs::read_dir(&p) {
                        let mut names: Vec<(bool, String)> = rd.flatten().map(|e| (e.path().is_dir(), e.file_name().to_string_lossy().to_string())).collect();
                        names.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.to_lowercase().cmp(&b.1.to_lowercase())));
                        for (j, (d, n)) in names.iter().take(h).enumerate() {
                            let ic = if *d { icons::FOLDER } else { icons::file_icon(n).0 };
                            g.set(px + 2, top + j, ic.chars().next().unwrap_or(' '), if *d { th.accent } else { th.dim }, None);
                            g.put(px + 4, top + j, n, if *d { th.accent } else { th.fg }, None, px + pw - 1);
                        }
                    }
                } else {
                    if self.tui.preview.as_ref().map(|(q, _)| *q != p).unwrap_or(true) {
                        let lines = match std::fs::metadata(&p) {
                            Ok(m) if m.len() < 400_000 => std::fs::read(&p)
                                .ok()
                                .filter(|b| !b.iter().take(4000).any(|c| *c == 0))
                                .map(|b| String::from_utf8_lossy(&b).lines().take(300).map(|l| l.replace('\t', "    ")).collect())
                                .unwrap_or_else(|| vec!["(binary file)".to_string()]),
                            Ok(_) => vec!["(large file)".to_string()],
                            Err(e) => vec![e.to_string()],
                        };
                        self.tui.preview = Some((p.clone(), lines));
                    }
                    if let Some((_, lines)) = &self.tui.preview {
                        let lang = crate::highlight::detect(&p);
                        let text = lines.join("\n");
                        let spans = crate::highlight::highlight(&text, lang, false);
                        let mut bi = 0usize;
                        let mut si = 0usize;
                        for (j, l) in lines.iter().enumerate() {
                            if j < h {
                                let mut x = px + 2;
                                let mut b = bi;
                                for ch in l.chars() {
                                    if x >= px + pw - 1 {
                                        break;
                                    }
                                    while si < spans.len() && spans[si].end <= b {
                                        si += 1;
                                    }
                                    let col = if si < spans.len() && spans[si].start <= b { syn_color(th, spans[si].tok) } else { th.fg };
                                    g.set(x, top + j, ch, col, None);
                                    x += 1;
                                    b += ch.len_utf8();
                                }
                            }
                            bi += l.len() + 1;
                        }
                    }
                }
            }
        }
        let hint = if self.tui.files.filtering {
            format!("filter: {}_   (Enter opens, Esc clears)", self.tui.files.filter)
        } else {
            "W/S move · D open · A up · Tab outline · / filter · n new · N folder · c duplicate · F2 rename · Del delete · Ctrl+C/X/V · o project · Esc menu".to_string()
        };
        self.draw_hintline(g, th, &hint);
    }

    // ------------------------------------------------------------------ tree (side bar in edit screen)

    fn tree_rows(&self) -> Vec<(usize, String, bool, PathBuf)> {
        let mut out = Vec::new();
        let Some(root) = self.workspace() else { return out };
        fn walk(dir: &Path, depth: usize, open: &std::collections::HashSet<PathBuf>, ex: &[String], out: &mut Vec<(usize, String, bool, PathBuf)>) {
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            let mut v: Vec<(String, bool, PathBuf)> = rd.flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path().is_dir(), e.path())).filter(|(n, _, _)| !ex.iter().any(|x| x == n)).collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            for (n, d, p) in v {
                let is_open = d && open.contains(&p);
                out.push((depth, n, d, p.clone()));
                if is_open && out.len() < 2000 {
                    walk(&p, depth + 1, open, ex, out);
                }
            }
        }
        let ex = self.settings.list("files.exclude");
        walk(&root, 0, &self.tui.tree_open, &ex, &mut out);
        out
    }

    fn tree_key(&mut self, k: K) {
        // Space = leader here too, so Space e closes the tree again
        if self.tui.pending == " " {
            self.tui.pending.clear();
            if let K::Ch(c) = k {
                self.leader(c);
            }
            return;
        }
        if k == K::Ch(' ') {
            self.tui.pending = " ".into();
            return;
        }
        let rows = self.tree_rows();
        let n = rows.len();
        match k {
            K::Ch('w') | K::Ch('W') | K::Up | K::Ch('k') if n > 0 => self.tui.tree_sel = (self.tui.tree_sel + n - 1) % n,
            K::Ch('s') | K::Ch('S') | K::Down | K::Ch('j') if n > 0 => self.tui.tree_sel = (self.tui.tree_sel + 1) % n,
            K::Ch('a') | K::Ch('A') | K::Left | K::Ch('h') => {
                if let Some((depth, _, is_dir, p)) = rows.get(self.tui.tree_sel).cloned() {
                    if is_dir && self.tui.tree_open.remove(&p) {
                        return;
                    }
                    // jump to the parent folder
                    if depth > 0 {
                        if let Some(parent) = p.parent() {
                            if let Some(i) = rows.iter().position(|r| r.3 == parent) {
                                self.tui.tree_sel = i;
                                self.tui.tree_open.remove(parent);
                            }
                        }
                    }
                }
            }
            K::Ch('d') | K::Ch('D') | K::Right | K::Ch('l') | K::Ch('e') | K::Ch('E') | K::Enter => {
                if let Some((_, _, is_dir, p)) = rows.get(self.tui.tree_sel).cloned() {
                    if is_dir {
                        if !self.tui.tree_open.remove(&p) {
                            self.tui.tree_open.insert(p);
                        }
                    } else {
                        self.tui_open_path(&p);
                    }
                }
            }
            K::Tab => self.tui.tree_focus = false,
            K::Esc => {
                self.tui.tree_focus = false;
                self.tui.screen = Screen::Home;
            }
            K::Ch('q') => {
                self.tui.tree = false;
                self.tui.tree_focus = false;
            }
            K::Ch(':') => {
                self.tui.tree_focus = false;
                self.tui.mode = VMode::Command;
                self.tui.cmd.clear();
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------ edit screen keys

    fn edit_key(&mut self, k: K) {
        // binary files: nothing to edit, only commands (:q, :e ...) and leaving
        if self.active_doc().map(|d| d.read_only).unwrap_or(false) && !matches!(self.tui.mode, VMode::Command | VMode::Search) {
            match k {
                K::Ch(':') => {
                    self.tui.mode = VMode::Command;
                    self.tui.cmd.clear();
                }
                K::Esc => self.tui.screen = Screen::Home,
                _ => self.tui_msg("Binary file - read only (:q closes it, Esc goes to the menu)".to_string(), true),
            }
            return;
        }
        if self.active_doc().is_none() {
            match k {
                K::Ch(':') => {
                    self.tui.mode = VMode::Command;
                    self.tui.cmd.clear();
                }
                _ if self.tui.mode == VMode::Command => self.cmdline_key(k),
                K::Esc => self.tui.screen = Screen::Home,
                _ => {}
            }
            return;
        }
        if !self.vim() {
            if matches!(self.tui.mode, VMode::Normal | VMode::Visual | VMode::VisualLine) {
                self.tui.mode = VMode::Insert;
            }
            if self.tui.mode == VMode::Insert {
                match k {
                    K::Ctrl('z') => {
                        self.tui.comp = None;
                        self.undo(false);
                        self.tui.edit_kind = 0;
                        return;
                    }
                    K::Ctrl('y') => {
                        self.tui.comp = None;
                        self.undo(true);
                        self.tui.edit_kind = 0;
                        return;
                    }
                    K::Ctrl('f') => {
                        self.tui.comp = None;
                        self.tui.mode = VMode::Search;
                        self.tui.cmd.clear();
                        return;
                    }
                    K::Ctrl('p') if self.tui.comp.is_none() => {
                        self.tui.mode = VMode::Command;
                        self.tui.cmd.clear();
                        return;
                    }
                    K::Ctrl('g') => {
                        self.search_next(true);
                        return;
                    }
                    _ => {}
                }
                // undo steps: one per word / run of deletions / line break
                let kind = match k {
                    K::Ch(c) if c.is_alphanumeric() || c == '_' => 1,
                    K::Ch(_) => 2,
                    K::Bs | K::Del | K::Ctrl('⌫') => 3,
                    K::Enter | K::Tab | K::STab => 4,
                    _ => 0,
                };
                if kind != 0 && (kind != self.tui.edit_kind || kind == 4) {
                    self.snap();
                }
                self.tui.edit_kind = kind;
            }
        }
        match self.tui.mode {
            VMode::Insert => self.insert_key(k),
            VMode::Command | VMode::Search => self.cmdline_key(k),
            VMode::Normal | VMode::Visual | VMode::VisualLine => self.normal_key(k),
        }
    }

    fn enter_insert(&mut self, at: usize) {
        self.snap();
        self.tui.mode = VMode::Insert;
        let a = at;
        self.set_cursor_anchor(a, a);
    }

    fn leave_insert(&mut self) {
        self.tui.mode = VMode::Normal;
        self.tui.comp = None;
        let cs = self.chars();
        let c = self.cursor();
        let s = line_start(&cs, c);
        let c = if c > s { c - 1 } else { c };
        self.set_cursor_anchor(c, clamp_normal(&cs, c));
    }

    fn insert_key(&mut self, k: K) {
        let es = EditorSettings::from(&self.settings);
        let unit = es.unit();
        let Some(d) = self.active_doc() else { return };
        let text = d.text.clone();
        let lang = d.lang;
        let cur = d.sel.1;
        // completion popup takes some keys
        if self.tui.comp.is_some() {
            match k {
                K::Down | K::Ctrl('n') => {
                    if let Some((_, items, sel)) = &mut self.tui.comp {
                        *sel = (*sel + 1) % items.len().max(1);
                    }
                    return;
                }
                K::Up | K::Ctrl('p') => {
                    if let Some((_, items, sel)) = &mut self.tui.comp {
                        *sel = (*sel + items.len().max(1) - 1) % items.len().max(1);
                    }
                    return;
                }
                K::Tab | K::Enter => {
                    if let Some((start, items, sel)) = self.tui.comp.take() {
                        if let Some(item) = items.get(sel) {
                            let a = completion::apply(&text, start, cur.max(start), item, &unit, es.auto_import || lang.id != "java");
                            self.set_text(a.text, a.cursor);
                        }
                    }
                    return;
                }
                K::Esc => {
                    self.tui.comp = None;
                    return;
                }
                _ => {}
            }
        }
        // a selection made with Shift(+Ctrl)+arrows: typing replaces it, Backspace/Del delete it
        let anchor = d.sel.0;
        let (text, cur) = if anchor != cur && matches!(k, K::Ch(_) | K::Enter | K::Tab | K::Bs | K::Del) {
            let cs: Vec<char> = text.chars().collect();
            let (a, b) = (anchor.min(cur), anchor.max(cur).min(cs.len()));
            let mut v = cs;
            v.drain(a..b);
            let t: String = v.into_iter().collect();
            if matches!(k, K::Bs | K::Del) {
                self.set_text(t, a);
                return;
            }
            (t, a)
        } else {
            (text, cur)
        };
        let sel = (cur, cur);
        let mut retrigger = false;
        match k {
            K::Esc if !self.vim() => {
                if anchor != cur {
                    // first Esc drops the selection, the next one goes to the menu
                    self.set_cursor_anchor(cur, cur);
                } else {
                    self.tui.comp = None;
                    self.tui.screen = Screen::Home;
                }
            }
            K::Esc => self.leave_insert(),
            K::Mv(dir, ctrl, shift) => {
                self.tui.comp = None;
                self.mod_move(dir, ctrl, shift);
                return;
            }
            K::Ch(c) => {
                let e = d::type_char(&text, sel, c, lang).unwrap_or_else(|| d::insert(&text, sel, &c.to_string()));
                self.set_text(e.text, e.sel.1);
                retrigger = c.is_alphanumeric() || c == '_' || c == '.' || c == '@' || c == ':' || c == '>';
            }
            K::Enter => {
                let e = d::enter(&text, sel, &unit, lang);
                self.set_text(e.text, e.sel.1);
            }
            K::Tab => {
                let e = d::tab(&text, sel, &unit, es.tab_size, false);
                self.set_text(e.text, e.sel.1);
            }
            K::STab => {
                let e = d::indent_lines(&text, sel, &unit, es.tab_size, true);
                self.set_text(e.text, e.sel.1);
            }
            K::Bs => {
                if cur > 0 {
                    let tab = EditorSettings::from(&self.settings).tab_size.max(1);
                    let e = d::backspace_pair(&text, sel).or_else(|| d::backspace_indent(&text, sel, tab)).unwrap_or_else(|| {
                        let cs: Vec<char> = text.chars().collect();
                        let mut cs2 = cs.clone();
                        cs2.remove(cur - 1);
                        d::Edit { text: cs2.into_iter().collect(), sel: (cur - 1, cur - 1) }
                    });
                    self.set_text(e.text, e.sel.1);
                    retrigger = self.tui.comp.is_some();
                }
            }
            K::Del => {
                let mut cs: Vec<char> = text.chars().collect();
                if cur < cs.len() {
                    cs.remove(cur);
                    self.set_text(cs.into_iter().collect(), cur);
                }
            }
            K::Ctrl(' ') => {
                self.tui_complete(true);
                return;
            }
            K::Ctrl('⌫') => {
                let cs: Vec<char> = text.chars().collect();
                let b = word_back(&cs, cur);
                let mut v = cs.clone();
                v.drain(b..cur);
                self.set_text(v.into_iter().collect(), b);
            }
            _ => {
                self.tui.comp = None;
                self.move_key(k, 1);
                return;
            }
        }
        if retrigger && self.settings.bool("editor.suggestOnTriggerCharacters") {
            self.tui_complete(false);
        } else if !matches!(k, K::Ch(_) | K::Bs) {
            self.tui.comp = None;
        }
    }

    fn tui_complete(&mut self, explicit: bool) {
        let Some(d) = self.active_doc() else { return };
        let cx = completion::Context { text: &d.text, cursor: d.sel.1, lang: d.lang, jdk: self.jdk_index.as_deref(), project: &self.project_classes, explicit };
        let r = completion::complete(&cx);
        let member = completion::is_member_pos(&d.text.chars().collect::<Vec<_>>(), r.start);
        if r.items.is_empty() || (!explicit && r.prefix.is_empty() && !member) || r.prefix.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
            self.tui.comp = None;
            return;
        }
        self.tui.comp = Some((r.start, r.items, 0));
    }

    /// Ctrl / Shift + arrows (like in VS Code):
    /// Ctrl+←/→ jumps by words, Shift selects, Ctrl+↑/↓ scrolls, Ctrl+Home/End go to the file start/end.
    /// In normal mode Shift starts a visual selection, in insert mode typing replaces the selection.
    fn mod_move(&mut self, dir: char, ctrl: bool, shift: bool) {
        let cs = self.chars();
        let Some((anchor, cur)) = self.active_doc().map(|d| d.sel) else { return };
        let tab = EditorSettings::from(&self.settings).tab_size.max(1);
        let insert = self.tui.mode == VMode::Insert;
        let visual = matches!(self.tui.mode, VMode::Visual | VMode::VisualLine);
        let n = cs.len();
        let mut t = match (dir, ctrl) {
            ('h', true) => word_left_vsc(&cs, cur),
            ('l', true) => {
                if insert || (shift && self.tui.mode == VMode::Insert) {
                    word_right_vsc(&cs, cur)
                } else {
                    // block cursor (normal / visual): land ON the last character of the word
                    let base = if cur < n && !(visual && cur < anchor) { cur + 1 } else { cur };
                    let e = word_right_vsc(&cs, base);
                    if e > base && e > 0 && cs.get(e - 1) != Some(&'\n') { e - 1 } else { e }
                }
            }
            ('h', false) => {
                if cur > 0 && (insert || shift) { cur - 1 } else { cur.saturating_sub(1).max(line_start(&cs, cur)) }
            }
            ('l', false) => {
                if insert || shift { (cur + 1).min(n) } else { (cur + 1).min(line_end(&cs, cur)) }
            }
            ('k', _) | ('j', _) => {
                // Ctrl+Up/Down jumps 5 lines at once
                let step = if ctrl { 5 } else { 1 };
                let (l, _) = line_col(&cs, cur);
                let want = self.tui.want_col.unwrap_or_else(|| disp_col(&cs, cur, tab));
                self.tui.want_col = Some(want);
                let nl = if dir == 'k' { l.saturating_sub(step) } else { (l + step).min(line_count(&cs) - 1) };
                if nl == l {
                    if dir == 'k' { line_start(&cs, cur) } else { line_end(&cs, cur) }
                } else {
                    idx_at_disp(&cs, nl, want, tab)
                }
            }
            ('0', true) => 0,
            ('$', true) => n,
            ('0', false) => {
                let f = first_non_blank(&cs, cur);
                if cur == f { line_start(&cs, cur) } else { f }
            }
            ('$', false) => line_end(&cs, cur),
            _ => return,
        };
        if dir != 'k' && dir != 'j' {
            self.tui.want_col = None;
        }
        if shift {
            match self.tui.mode {
                VMode::Insert => self.set_cursor_anchor(anchor, t),
                VMode::Visual | VMode::VisualLine => {
                    // visual selections include the cursor character
                    if t > anchor && t > 0 && ((dir == 'l' && !ctrl) || dir == '$') {
                        t -= 1;
                    }
                    self.set_cursor(t.min(n.saturating_sub(1)));
                }
                _ => {
                    self.tui.mode = VMode::Visual;
                    if t > cur && t > 0 && ((dir == 'l' && !ctrl) || dir == '$') {
                        t -= 1;
                    }
                    self.set_cursor_anchor(cur, t.min(n.saturating_sub(1)));
                }
            }
        } else if insert {
            self.set_cursor_anchor(t, t);
        } else if visual {
            self.set_cursor(clamp_normal(&cs, t));
        } else {
            let t = clamp_normal(&cs, t);
            self.set_cursor_anchor(t, t);
        }
    }

    /// Cursor movement shared by normal / visual / insert mode.
    fn move_key(&mut self, k: K, n: usize) -> bool {
        let cs = self.chars();
        let cur = self.cursor();
        let tab = EditorSettings::from(&self.settings).tab_size.max(1);
        let page = self.tui.ed_geo.h.max(2);
        let vert = |lines: isize, this: &mut App| {
            let (l, _) = line_col(&cs, cur);
            let want = this.tui.want_col.unwrap_or_else(|| disp_col(&cs, cur, tab));
            this.tui.want_col = Some(want);
            let nl = (l as isize + lines).clamp(0, line_count(&cs) as isize - 1) as usize;
            idx_at_disp(&cs, nl, want, tab)
        };
        let insert = self.tui.mode == VMode::Insert;
        let new = match k {
            K::Left | K::Ch('h') if !insert || k == K::Left => {
                let s = line_start(&cs, cur);
                cur.saturating_sub(n).max(s)
            }
            K::Right | K::Ch('l') if !insert || k == K::Right => {
                let e = line_end(&cs, cur);
                (cur + n).min(e)
            }
            K::Up | K::Ch('k') if !insert || k == K::Up => vert(-(n as isize), self),
            K::Down | K::Ch('j') if !insert || k == K::Down => vert(n as isize, self),
            K::PgUp | K::Ctrl('u') | K::Ctrl('b') => vert(-((page / 2) as isize), self),
            K::PgDn | K::Ctrl('f') => vert((page / 2) as isize, self),
            K::Home => line_start(&cs, cur),
            K::End => line_end(&cs, cur),
            _ => return false,
        };
        if !matches!(k, K::Up | K::Down | K::Ch('j') | K::Ch('k') | K::PgUp | K::PgDn | K::Ctrl(_)) {
            self.tui.want_col = None;
        }
        let new = if insert || matches!(self.tui.mode, VMode::Visual | VMode::VisualLine) && matches!(k, K::End) { new } else { clamp_normal(&cs, new) };
        if matches!(self.tui.mode, VMode::Visual | VMode::VisualLine) {
            self.set_cursor(new);
        } else {
            self.set_cursor_anchor(new, new);
        }
        true
    }

    /// Target of a motion (char index) and whether it is linewise / inclusive.
    fn motion(&mut self, c: char, n: usize) -> Option<(usize, bool, bool)> {
        let cs = self.chars();
        let cur = self.cursor();
        let tab = EditorSettings::from(&self.settings).tab_size.max(1);
        Some(match c {
            'h' => (cur.saturating_sub(n).max(line_start(&cs, cur)), false, false),
            'l' => ((cur + n).min(line_end(&cs, cur)), false, false),
            'j' | 'k' => {
                let (l, _) = line_col(&cs, cur);
                let nl = if c == 'j' { (l + n).min(line_count(&cs) - 1) } else { l.saturating_sub(n) };
                let want = self.tui.want_col.unwrap_or_else(|| disp_col(&cs, cur, tab));
                self.tui.want_col = Some(want);
                (idx_at_disp(&cs, nl, want, tab), true, false)
            }
            'w' => {
                let mut i = cur;
                for _ in 0..n {
                    i = word_fwd(&cs, i);
                }
                (i, false, false)
            }
            'b' => {
                let mut i = cur;
                for _ in 0..n {
                    i = word_back(&cs, i);
                }
                (i, false, false)
            }
            'e' => {
                let mut i = cur;
                for _ in 0..n {
                    i = word_end(&cs, i);
                }
                (i, false, true)
            }
            '0' => (line_start(&cs, cur), false, false),
            '^' => (first_non_blank(&cs, cur), false, false),
            '$' => {
                let mut i = cur;
                for k in 0..n {
                    if k > 0 {
                        i = (line_end(&cs, i) + 1).min(cs.len());
                    }
                }
                (line_end(&cs, i).saturating_sub(1).max(line_start(&cs, i)), false, true)
            }
            'G' => {
                let l = if self.tui.count_given { n.saturating_sub(1) } else { line_count(&cs) - 1 };
                (first_non_blank(&cs, idx_of(&cs, l, 0)), true, false)
            }
            '}' | '{' => {
                let (mut l, _) = line_col(&cs, cur);
                let total = line_count(&cs);
                let empty = |l: usize| {
                    let s = idx_of(&cs, l, 0);
                    line_end(&cs, s) == s
                };
                for _ in 0..n {
                    if c == '}' {
                        l += 1;
                        while l < total - 1 && !empty(l) {
                            l += 1;
                        }
                        l = l.min(total - 1);
                    } else {
                        l = l.saturating_sub(1);
                        while l > 0 && !empty(l) {
                            l -= 1;
                        }
                    }
                }
                (idx_of(&cs, l, 0), false, false)
            }
            _ => return None,
        })
    }

    fn normal_key(&mut self, k: K) {
        let visual = matches!(self.tui.mode, VMode::Visual | VMode::VisualLine);
        // count
        if let K::Ch(c) = k {
            if c.is_ascii_digit() && (c != '0' || !self.tui.count.is_empty()) && !self.tui.pending.ends_with('r') && !self.tui.pending.ends_with('f') {
                self.tui.count.push(c);
                return;
            }
        }
        let n = self.tui.count.parse::<usize>().unwrap_or(1).max(1);
        self.tui.count_given = !self.tui.count.is_empty();
        self.tui.count.clear();
        let pending = std::mem::take(&mut self.tui.pending);

        // multi-key sequences
        if !pending.is_empty() {
            let K::Ch(c) = k else {
                if k != K::Esc {
                    self.normal_key(k);
                }
                return;
            };
            match pending.as_str() {
                "g" => match c {
                    'g' => {
                        let cs = self.chars();
                        let l = if self.tui.count_given { n - 1 } else { 0 };
                        let i = first_non_blank(&cs, idx_of(&cs, l, 0));
                        if visual { self.set_cursor(i) } else { self.set_cursor_anchor(i, i) }
                    }
                    't' => self.tui_cycle_buffer(true),
                    'T' => self.tui_cycle_buffer(false),
                    'd' => self.pending_cmds.push("editor.action.goToDeclaration".into()),
                    _ => {}
                },
                " " => self.leader(c),
                "r" => {
                    self.snap();
                    let mut cs = self.chars();
                    let cur = self.cursor();
                    for i in cur..(cur + n).min(line_end(&cs, cur)) {
                        cs[i] = c;
                    }
                    self.set_text(cs.into_iter().collect(), cur);
                }
                "f" | "F" | "t" | "T" => {
                    let cs = self.chars();
                    let cur = self.cursor();
                    let (s, e) = (line_start(&cs, cur), line_end(&cs, cur));
                    let found = if pending == "f" || pending == "t" {
                        (cur + 1..e).find(|i| cs[*i] == c).map(|i| if pending == "t" { i - 1 } else { i })
                    } else {
                        (s..cur).rev().find(|i| cs[*i] == c).map(|i| if pending == "T" { i + 1 } else { i })
                    };
                    if let Some(i) = found {
                        if visual { self.set_cursor(i) } else { self.set_cursor_anchor(i, i) }
                    }
                }
                p if p.len() == 1 && "dcy<>".contains(p) => {
                    let op = p.chars().next().unwrap();
                    if c.is_ascii_digit() && c != '0' {
                        self.tui.pending = p.to_string();
                        self.tui.count = format!("{}{}", if self.tui.count_given { n.to_string() } else { String::new() }, c);
                        return;
                    }
                    if c == op || (op == 'c' && c == 'c') {
                        self.op_lines(op, n);
                    } else if c == 'g' {
                        self.tui.pending = format!("{op}g");
                    } else if c == 'i' || c == 'a' {
                        self.tui.pending = format!("{op}{c}");
                    } else {
                        // cw behaves like ce in vim
                        let mc = if op == 'c' && c == 'w' { 'e' } else { c };
                        if let Some((to, linewise, incl)) = self.motion(mc, n) {
                            self.op_range(op, to, linewise, incl);
                        }
                    }
                }
                p if p.len() == 2 && p.ends_with('g') && c == 'g' => {
                    let op = p.chars().next().unwrap();
                    let cs = self.chars();
                    self.op_range(op, idx_of(&cs, 0, 0), true, false);
                }
                p if p.len() == 2 && (p.ends_with('i') || p.ends_with('a')) => {
                    // text objects: iw aw i( a( i" ...
                    let op = p.chars().next().unwrap();
                    let around = p.ends_with('a');
                    if let Some((a, b)) = self.text_object(c, around) {
                        self.op_span(op, a, b, false);
                    }
                }
                _ => {}
            }
            return;
        }

        if let K::Mv(dir, ctrl, shift) = k {
            self.mod_move(dir, ctrl, shift);
            return;
        }
        if self.move_key(k, n) {
            return;
        }
        let cs = self.chars();
        let cur = self.cursor();
        match k {
            K::Esc => {
                if visual {
                    self.tui.mode = VMode::Normal;
                    self.set_cursor_anchor(cur, cur);
                } else {
                    // Esc in normal mode: just cancel; the files menu comes with :q / :wq
                    self.tui.pending.clear();
                    self.tui.count.clear();
                    let a = self.active_doc().map(|d| d.sel.0).unwrap_or(cur);
                    if a != cur {
                        self.set_cursor_anchor(cur, cur);
                    }
                }
            }
            K::Enter => {
                let (l, _) = line_col(&cs, cur);
                let i = first_non_blank(&cs, idx_of(&cs, (l + n).min(line_count(&cs) - 1), 0));
                self.set_cursor_anchor(i, i);
            }
            K::Ctrl('r') => self.undo(true),
            K::Ch(c) if visual => self.visual_char(c, n),
            K::Ch(c) => match c {
                'i' => self.enter_insert(cur),
                'a' => self.enter_insert((cur + 1).min(line_end(&cs, cur))),
                'I' => self.enter_insert(first_non_blank(&cs, cur)),
                'A' => self.enter_insert(line_end(&cs, cur)),
                'o' | 'O' => {
                    self.snap();
                    let es = EditorSettings::from(&self.settings);
                    let text: String = cs.iter().collect();
                    let e = d::insert_line(&text, (cur, cur), c == 'o');
                    let _ = es;
                    self.set_text(e.text, e.sel.1);
                    self.tui.mode = VMode::Insert;
                }
                'x' => {
                    if cur < line_end(&cs, cur) {
                        self.op_span('d', cur, (cur + n).min(line_end(&cs, cur)), false);
                    }
                }
                'X' => {
                    let s = line_start(&cs, cur);
                    if cur > s {
                        self.op_span('d', cur.saturating_sub(n).max(s), cur, false);
                    }
                }
                's' => {
                    let e = (cur + n).min(line_end(&cs, cur));
                    self.op_span('c', cur, e, false);
                }
                'S' => self.op_lines('c', n),
                'D' => self.op_span('d', cur, line_end(&cs, cur), false),
                'C' => self.op_span('c', cur, line_end(&cs, cur), false),
                'Y' => self.op_lines('y', n),
                'p' | 'P' => self.put(c == 'p', n),
                'J' => {
                    self.snap();
                    let mut v = cs.clone();
                    let mut at = cur;
                    for _ in 0..n.max(1) {
                        let e = line_end(&v, at);
                        if e >= v.len() {
                            break;
                        }
                        let mut s2 = e + 1;
                        while s2 < v.len() && (v[s2] == ' ' || v[s2] == '\t') {
                            s2 += 1;
                        }
                        v.splice(e..s2, [' ']);
                        at = e;
                    }
                    self.set_text(v.into_iter().collect(), at);
                }
                'u' => self.undo(false),
                '~' => {
                    self.snap();
                    let mut v = cs.clone();
                    let e = (cur + n).min(line_end(&v, cur));
                    for ch in v.iter_mut().take(e).skip(cur) {
                        *ch = if ch.is_uppercase() { ch.to_lowercase().next().unwrap_or(*ch) } else { ch.to_uppercase().next().unwrap_or(*ch) };
                    }
                    let to = e.min(line_end(&v, cur).saturating_sub(1)).max(line_start(&v, cur));
                    self.set_text(v.into_iter().collect(), to);
                }
                'v' => {
                    self.tui.mode = VMode::Visual;
                    self.set_cursor_anchor(cur, cur);
                }
                'V' => {
                    self.tui.mode = VMode::VisualLine;
                    self.set_cursor_anchor(cur, cur);
                }
                ':' => {
                    self.tui.mode = VMode::Command;
                    self.tui.cmd.clear();
                }
                '/' => {
                    self.tui.mode = VMode::Search;
                    self.tui.cmd.clear();
                }
                'n' | 'N' => self.search_next(c == 'n'),
                '*' => {
                    let (a, b) = self.text_object('w', false).unwrap_or((cur, cur));
                    self.tui.search = cs[a..b].iter().collect();
                    self.search_next(true);
                }
                'g' | ' ' | 'r' | 'f' | 'F' | 't' | 'T' | 'd' | 'c' | 'y' | '<' | '>' => {
                    if self.tui.count_given {
                        self.tui.count = n.to_string();
                    }
                    self.tui.pending = c.to_string();
                }
                '%' => {
                    if let Some(i) = match_bracket(&cs, cur) {
                        self.set_cursor_anchor(i, i);
                    }
                }
                _ => {
                    if let Some((to, _, _)) = self.motion(c, n) {
                        let to = clamp_normal(&cs, to);
                        self.set_cursor_anchor(to, to);
                    }
                }
            },
            _ => {}
        }
    }

    fn leader(&mut self, c: char) {
        match c {
            // like nvim-tree: open + focus, or close when it already has the focus
            'e' => {
                if self.tui.tree && self.tui.tree_focus {
                    self.tui.tree = false;
                    self.tui.tree_focus = false;
                } else {
                    self.tui.tree = true;
                    self.tui.tree_focus = true;
                }
            }
            'f' => self.tui_open_files(None),
            't' => self.tui_toggle_term(),
            'r' => {
                self.save_all(false);
                self.run();
            }
            'h' => self.tui.screen = Screen::Home,
            'w' => {
                self.tui_write(None);
            }
            'q' => self.tui_close_buffer(false),
            'c' => self.open_theme_pick(),
            '?' => self.tui.help = true,
            _ => {}
        }
    }

    fn visual_char(&mut self, c: char, n: usize) {
        let cs = self.chars();
        let (a, b) = self.active_doc().map(|d| d.sel).unwrap_or((0, 0));
        let (s, e) = (a.min(b), a.max(b));
        let linewise = self.tui.mode == VMode::VisualLine;
        let (s, e) = if linewise { (line_start(&cs, s), (line_end(&cs, e) + 1).min(cs.len())) } else { (s, (e + 1).min(cs.len())) };
        match c {
            'd' | 'x' => {
                self.op_span('d', s, e, linewise);
                self.tui.mode = VMode::Normal;
            }
            'y' => {
                self.op_span('y', s, e, linewise);
                self.tui.mode = VMode::Normal;
            }
            'c' | 's' => {
                self.tui.mode = VMode::Normal;
                self.op_span('c', s, if linewise { e.saturating_sub(1).max(s) } else { e }, false);
            }
            '>' | '<' => {
                self.snap();
                let es = EditorSettings::from(&self.settings);
                let text: String = cs.iter().collect();
                let ed = d::indent_lines(&text, (s, e.saturating_sub(1).max(s)), &es.unit(), es.tab_size, c == '<');
                self.set_text(ed.text, s);
                self.tui.mode = VMode::Normal;
            }
            'v' => self.tui.mode = if self.tui.mode == VMode::Visual { VMode::Normal } else { VMode::Visual },
            'V' => self.tui.mode = if self.tui.mode == VMode::VisualLine { VMode::Normal } else { VMode::VisualLine },
            'o' => self.set_cursor_anchor(b, a),
            ':' => {
                self.tui.mode = VMode::Command;
                self.tui.cmd = "'<,'>".into();
            }
            'p' => {
                self.op_span('d', s, e, linewise);
                self.tui.mode = VMode::Normal;
                self.put(false, 1);
            }
            'g' | 'f' | 't' | 'F' | 'T' => self.tui.pending = c.to_string(),
            'u' | 'U' => {
                self.snap();
                let mut v = cs.clone();
                for ch in v.iter_mut().take(e).skip(s) {
                    *ch = if c == 'u' { ch.to_lowercase().next().unwrap_or(*ch) } else { ch.to_uppercase().next().unwrap_or(*ch) };
                }
                self.set_text(v.into_iter().collect(), s);
                self.tui.mode = VMode::Normal;
            }
            _ => {
                if let Some((to, _, _)) = self.motion(c, n) {
                    self.set_cursor(to.min(cs.len()));
                }
            }
        }
    }

    fn text_object(&self, c: char, around: bool) -> Option<(usize, usize)> {
        let cs = self.chars();
        let cur = self.cursor().min(cs.len().saturating_sub(1));
        if cs.is_empty() {
            return None;
        }
        match c {
            'w' | 'W' => {
                let k = cls(cs[cur]);
                let mut a = cur;
                while a > 0 && cls(cs[a - 1]) == k && cs[a - 1] != '\n' {
                    a -= 1;
                }
                let mut b = cur;
                while b < cs.len() && cls(cs[b]) == k && cs[b] != '\n' {
                    b += 1;
                }
                if around {
                    while b < cs.len() && (cs[b] == ' ' || cs[b] == '\t') {
                        b += 1;
                    }
                }
                Some((a, b))
            }
            '(' | ')' | 'b' | '{' | '}' | 'B' | '[' | ']' | '<' | '>' => {
                let (o, cl) = match c {
                    '(' | ')' | 'b' => ('(', ')'),
                    '{' | '}' | 'B' => ('{', '}'),
                    '[' | ']' => ('[', ']'),
                    _ => ('<', '>'),
                };
                let mut depth = 0;
                let mut a = None;
                let mut i = cur + 1;
                while i > 0 {
                    i -= 1;
                    if cs[i] == cl && i != cur {
                        depth += 1;
                    } else if cs[i] == o {
                        if depth == 0 {
                            a = Some(i);
                            break;
                        }
                        depth -= 1;
                    }
                }
                let a = a?;
                let b = match_bracket(&cs, a)?;
                Some(if around { (a, b + 1) } else { (a + 1, b) })
            }
            '"' | '\'' | '`' => {
                let s = line_start(&cs, cur);
                let e = line_end(&cs, cur);
                let a = (s..=cur).rev().find(|i| cs[*i] == c)?;
                let b = (cur.max(a + 1)..e).find(|i| cs[*i] == c)?;
                Some(if around { (a, b + 1) } else { (a + 1, b) })
            }
            _ => None,
        }
    }

    /// Apply an operator from the cursor to `to`.
    fn op_range(&mut self, op: char, to: usize, linewise: bool, inclusive: bool) {
        let cs = self.chars();
        let cur = self.cursor();
        let (mut a, mut b) = (cur.min(to), cur.max(to));
        if inclusive {
            b = (b + 1).min(cs.len());
        }
        if linewise {
            a = line_start(&cs, a);
            b = (line_end(&cs, b) + 1).min(cs.len());
        }
        self.op_span(op, a, b, linewise);
    }

    fn op_lines(&mut self, op: char, n: usize) {
        let cs = self.chars();
        let cur = self.cursor();
        let a = line_start(&cs, cur);
        let mut e = cur;
        for _ in 0..n {
            e = (line_end(&cs, e) + 1).min(cs.len());
        }
        if op == 'c' {
            // keep the indentation, replace the rest
            let s = first_non_blank(&cs, cur);
            let end = line_end(&cs, e.saturating_sub(1).max(a));
            self.op_span('c', s, end, false);
            return;
        }
        if op == '>' || op == '<' {
            self.snap();
            let es = EditorSettings::from(&self.settings);
            let text: String = cs.iter().collect();
            let ed = d::indent_lines(&text, (a, e.saturating_sub(1).max(a)), &es.unit(), es.tab_size, op == '<');
            let ncs: Vec<char> = ed.text.chars().collect();
            let to = first_non_blank(&ncs, a);
            self.set_text(ed.text, to);
            return;
        }
        self.op_span(op, a, e, true);
    }

    fn op_span(&mut self, op: char, a: usize, b: usize, linewise: bool) {
        let cs = self.chars();
        let (a, b) = (a.min(cs.len()), b.min(cs.len()));
        let mut taken: String = cs[a..b].iter().collect();
        if linewise && !taken.ends_with('\n') {
            taken.push('\n');
        }
        self.tui.reg = (taken.clone(), linewise);
        self.ctx.copy_text(taken);
        match op {
            'y' => {
                self.set_cursor_anchor(a, a);
                let lines = self.tui.reg.0.matches('\n').count();
                if lines > 1 {
                    self.tui_msg(format!("{lines} lines yanked"), false);
                }
            }
            'd' | 'c' => {
                self.snap();
                let mut v = cs.clone();
                // deleting the last line(s): also take the newline before
                let (mut a2, b2) = (a, b);
                if linewise && b2 == v.len() && a2 > 0 && op == 'd' && !(b2 > a2 && v[b2 - 1] == '\n') {
                    a2 -= 1;
                }
                v.drain(a2..b2);
                let at = a2.min(v.len());
                if op == 'c' {
                    self.set_text(v.into_iter().collect(), at);
                    self.tui.mode = VMode::Insert;
                } else {
                    let to = if linewise { first_non_blank(&v, at.min(v.len())) } else { clamp_normal(&v, at) };
                    self.set_text(v.into_iter().collect(), to);
                }
            }
            _ => {}
        }
    }

    fn put(&mut self, after: bool, n: usize) {
        let (text, linewise) = self.tui.reg.clone();
        let clip = text;
        if clip.is_empty() {
            return;
        }
        self.snap();
        let mut cs = self.chars();
        let cur = self.cursor();
        let ins: String = clip.repeat(n.max(1));
        let ins_c: Vec<char> = ins.chars().collect();
        if linewise {
            let at = if after {
                let e = line_end(&cs, cur);
                if e >= cs.len() {
                    cs.push('\n');
                    let mut l = ins_c.clone();
                    if l.last() == Some(&'\n') {
                        l.pop();
                    }
                    let at = cs.len();
                    cs.extend(l);
                    let to = first_non_blank(&cs, at);
                    self.set_text(cs.into_iter().collect(), to);
                    return;
                }
                e + 1
            } else {
                line_start(&cs, cur)
            };
            cs.splice(at..at, ins_c);
            let to = first_non_blank(&cs, at);
            self.set_text(cs.into_iter().collect(), to);
        } else {
            let at = if after && cur < line_end(&cs, cur) { cur + 1 } else { cur };
            let len = ins_c.len();
            cs.splice(at..at, ins_c);
            self.set_text(cs.into_iter().collect(), at + len.saturating_sub(1));
        }
    }

    fn tui_paste(&mut self, t: &str) {
        let Some(d) = self.active_doc() else { return };
        let text = d.text.clone();
        let cur = d.sel.1;
        self.snap();
        if matches!(self.tui.mode, VMode::Visual | VMode::VisualLine) {
            self.visual_char('d', 1);
        }
        let cur = if self.tui.mode == VMode::Insert { cur } else { self.cursor() };
        let text = if self.tui.mode == VMode::Insert { text } else { self.active_doc().map(|d| d.text.clone()).unwrap_or_default() };
        let e = d::insert(&text, (cur, cur), &t.replace("\r\n", "\n"));
        self.set_text(e.text, e.sel.1);
    }

    fn tui_copy(&mut self, ctx: &egui::Context, cut: bool) {
        let Some(d) = self.active_doc() else { return };
        let (a, b) = d.sel;
        let cs: Vec<char> = d.text.chars().collect();
        if matches!(self.tui.mode, VMode::Visual | VMode::VisualLine) {
            self.visual_char(if cut { 'd' } else { 'y' }, 1);
        } else if a != b {
            let (s, e) = (a.min(b), a.max(b).min(cs.len()));
            let t: String = cs[s..e].iter().collect();
            self.tui.reg = (t.clone(), false);
            ctx.copy_text(t);
            if cut {
                self.snap();
                let mut v = cs.clone();
                v.drain(s..e);
                self.set_text(v.into_iter().collect(), s);
            }
        } else {
            // nothing selected: the whole line, like most editors
            let s = line_start(&cs, a);
            let e = (line_end(&cs, a) + 1).min(cs.len());
            if cut {
                self.op_span('d', s, e, true);
            } else {
                self.tui.reg = (cs[s..e].iter().collect(), true);
                ctx.copy_text(cs[s..e].iter().collect());
            }
        }
    }

    fn search_next(&mut self, fwd: bool) {
        if self.tui.search.is_empty() {
            return;
        }
        let cs = self.chars();
        let cur = self.cursor();
        let q: Vec<char> = self.tui.search.chars().collect();
        let smart = self.tui.search.chars().any(|c| c.is_uppercase());
        let eq = |a: char, b: char| if smart { a == b } else { a.to_lowercase().eq(b.to_lowercase()) };
        let hit = |i: usize| i + q.len() <= cs.len() && (0..q.len()).all(|k| eq(cs[i + k], q[k]));
        let n = cs.len();
        let found = if fwd { (cur + 1..n).chain(0..=cur.min(n)).find(|i| hit(*i)) } else { (0..cur).rev().chain((cur..n).rev()).find(|i| hit(*i)) };
        match found {
            Some(i) => {
                self.set_cursor_anchor(i, i);
                self.tui_msg(format!("/{}", self.tui.search), false);
            }
            None => self.tui_msg(format!("E486: Pattern not found: {}", self.tui.search), true),
        }
    }

    // ------------------------------------------------------------------ command line

    fn cmdline_key(&mut self, k: K) {
        match k {
            K::Esc => {
                self.tui.mode = VMode::Normal;
                self.tui.cmd.clear();
            }
            K::Bs => {
                if self.tui.cmd.pop().is_none() {
                    self.tui.mode = VMode::Normal;
                }
            }
            K::Enter => {
                let cmd = std::mem::take(&mut self.tui.cmd);
                let search = self.tui.mode == VMode::Search;
                self.tui.mode = VMode::Normal;
                if search {
                    if !cmd.is_empty() {
                        self.tui.search = cmd;
                    }
                    self.search_next(true);
                } else {
                    self.ex(cmd.trim());
                }
            }
            K::Tab => self.complete_cmdline(),
            K::Ch(c) => self.tui.cmd.push(c),
            _ => {}
        }
    }

    fn complete_cmdline(&mut self) {
        // path completion for :e and theme names for :colo
        let cmd = self.tui.cmd.clone();
        if let Some(rest) = cmd.strip_prefix("colo ").or_else(|| cmd.strip_prefix("colorscheme ")) {
            let names: Vec<&str> = themes().iter().map(|t| t.name).chain(["IDE theme"]).collect();
            if let Some(n) = names.iter().find(|n| n.to_lowercase().starts_with(&rest.to_lowercase())) {
                let head = cmd.split(' ').next().unwrap_or("colo");
                self.tui.cmd = format!("{head} {n}");
            }
            return;
        }
        if let Some(rest) = cmd.strip_prefix("mv ").or_else(|| cmd.strip_prefix("mv! ")).or_else(|| cmd.strip_prefix("move ")) {
            // Linux-style paths from the project folder: complete the last word
            let Some(root) = self.mv_root() else { return };
            let cwd = self.mv_cwd(&root);
            let start = rest.rfind(' ').map(|i| i + 1).unwrap_or(0);
            let word = &rest[start..];
            let (dir_part, part) = match word.rfind('/') {
                Some(i) => (&word[..=i], &word[i + 1..]),
                None => ("", word),
            };
            let dir = if dir_part.is_empty() { Ok(cwd.clone()) } else { crate::upath::resolve(&root, &cwd, dir_part) };
            let Ok(dir) = dir else { return };
            if let Ok(rd) = std::fs::read_dir(&dir) {
                let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.to_lowercase().starts_with(&part.to_lowercase())).collect();
                names.sort();
                if let Some(n) = names.first() {
                    let slash = if dir.join(n).is_dir() { "/" } else { "" };
                    let lead = dir_part;
                    let head = &cmd[..cmd.len() - rest.len()];
                    self.tui.cmd = format!("{head}{}{lead}{n}{slash}", &rest[..start]);
                }
            }
            return;
        }
        if let Some(rest) = cmd.strip_prefix("e ") {
            let base = if self.tui.screen == Screen::Files { self.tui.files.dir.clone() } else { self.workspace().unwrap_or_default() };
            let (dir, part) = match rest.rfind(['/', '\\']) {
                Some(i) => (base.join(&rest[..i]), &rest[i + 1..]),
                None => (base.clone(), rest),
            };
            if let Ok(rd) = std::fs::read_dir(&dir) {
                let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.to_lowercase().starts_with(&part.to_lowercase())).collect();
                names.sort();
                if let Some(n) = names.first() {
                    let prefix = &rest[..rest.len() - part.len()];
                    let slash = if dir.join(n).is_dir() { "/" } else { "" };
                    self.tui.cmd = format!("e {prefix}{n}{slash}");
                }
            }
        }
    }

    /// The project folder (`/` and `~` in `:mv`), else the folder shown in Files.
    fn mv_root(&self) -> Option<PathBuf> {
        self.workspace().or_else(|| Some(self.tui.files.dir.clone()).filter(|d| !d.as_os_str().is_empty()))
    }

    /// Current folder for relative `:mv` paths: the folder the files screen shows,
    /// in the editor the folder of the open file.
    fn mv_cwd(&self, root: &Path) -> PathBuf {
        let d = if self.tui.screen == Screen::Edit {
            self.active_doc().and_then(|d| d.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)))
        } else {
            Some(self.tui.files.dir.clone())
        };
        d.filter(|d| d.starts_with(root)).unwrap_or_else(|| root.to_path_buf())
    }

    /// `:mv <file> <destination>` with Linux-style paths from the project folder
    /// (`:mv ./src/Main.java ./src/game/`). `:mv <destination>` moves the open file,
    /// `:mv!` overwrites an existing file.
    fn tui_mv(&mut self, arg: &str, force: bool) {
        use crate::upath;
        let Some(root) = self.mv_root() else {
            self.tui_msg("mv: open a project first", true);
            return;
        };
        let cwd = self.mv_cwd(&root);
        let args = upath::split_args(arg);
        let cur = self.active_doc().and_then(|d| d.path.clone()).filter(|_| self.tui.screen == Screen::Edit);
        let (src_a, dest_a) = match args.as_slice() {
            [s, d] => (s.clone(), d.clone()),
            [d] if cur.is_some() => ("%".to_string(), d.clone()),
            _ => {
                self.tui_msg("Usage: :mv Main.java Test/   (relative to the current folder, /… or ~/… from the project folder)", true);
                return;
            }
        };
        let src = if src_a == "%" { cur.ok_or_else(|| "mv: no open file".to_string()) } else { upath::resolve(&root, &cwd, &src_a) };
        let (src, dest0) = match (src, upath::resolve(&root, &cwd, &dest_a)) {
            (Ok(s), Ok(d)) => (s, d),
            (Err(e), _) | (_, Err(e)) => {
                self.tui_msg(format!("mv: {e}"), true);
                return;
            }
        };
        if !src.exists() {
            self.tui_msg(format!("mv: cannot stat '{}': No such file or directory", upath::show(&root, &src)), true);
            return;
        }
        if src == root {
            self.tui_msg("mv: cannot move the project folder itself", true);
            return;
        }
        let dest = upath::mv_target(&src, &dest_a, &dest0);
        if dest == src {
            return;
        }
        if dest.starts_with(&src) {
            self.tui_msg(format!("mv: cannot move '{}' into itself", upath::show(&root, &src)), true);
            return;
        }
        if dest.exists() {
            if !force || dest.is_dir() {
                self.tui_msg(format!("mv: '{}' already exists{}", upath::show(&root, &dest), if dest.is_dir() { "" } else { "  (:mv! overwrites)" }), true);
                return;
            }
            let _ = std::fs::remove_file(&dest);
        }
        if let Some(par) = dest.parent() {
            let _ = std::fs::create_dir_all(par);
        }
        if let Err(e) = crate::fileops::move_path(&src, &dest) {
            self.tui_msg(format!("mv: {e}"), true);
            return;
        }
        self.explorer.undo_moves.push((src.clone(), dest.clone()));
        self.on_path_renamed(&src, &dest);
        // a .java file in another folder gets the matching package line
        let mut extra = String::new();
        let dirty = self.tabs.iter().any(|t| t.doc().map(|d| d.path.as_deref() == Some(dest.as_path()) && d.dirty).unwrap_or(false));
        if dest.is_file() && !dirty {
            // new file name: the class inside gets it too (Util.java → Helper.java: class Helper)
            if src.file_stem() != dest.file_stem() {
                crate::fileops::fix_java_copy(&src, &dest);
                for t in self.tabs.iter_mut() {
                    if let Some(d) = t.doc_mut() {
                        if d.path.as_deref() == Some(dest.as_path()) {
                            d.reload();
                        }
                    }
                }
            }
            let roots = crate::java::layout(&root, &self.settings).src_roots;
            if let Some(p) = upath::fix_java_package(&dest, &roots) {
                extra = format!("  ·  package {p}");
                for t in self.tabs.iter_mut() {
                    if let Some(d) = t.doc_mut() {
                        if d.path.as_deref() == Some(dest.as_path()) {
                            d.reload();
                        }
                    }
                }
            }
        }
        self.explorer.refresh();
        if self.tui.screen == Screen::Files {
            let mut dir = self.tui.files.dir.clone();
            if !dir.exists() {
                dir = dest.parent().map(Path::to_path_buf).unwrap_or(root.clone());
            }
            self.load_dir(dir, Some(&dest));
        }
        self.tui_msg(format!("{} → {}{extra}", upath::show(&root, &src), upath::show(&root, &dest)), false);
    }

    fn tui_write(&mut self, name: Option<&str>) -> bool {
        let a = self.active;
        if self.active_doc().is_none() {
            return false;
        }
        if let Some(n) = name.filter(|n| !n.is_empty()) {
            let base = self.active_doc().and_then(|d| d.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf))).or_else(|| self.workspace()).unwrap_or_default();
            let p = if Path::new(n).is_absolute() { PathBuf::from(n) } else { base.join(n) };
            if let Some(d) = self.active_doc_mut() {
                d.set_path(p);
            }
        }
        if self.active_doc().map(|d| d.path.is_none()).unwrap_or(false) {
            self.tui_msg("E32: No file name  (:w name)", true);
            return false;
        }
        let ok = self.save_tab(a, false);
        if ok {
            let (name, lines, bytes) = self.active_doc().map(|d| (d.title(), d.text.matches('\n').count() + 1, d.text.len())).unwrap_or_default();
            self.tui_msg(format!("\"{name}\" {lines}L, {bytes}B written"), false);
        }
        ok
    }

    fn tui_close_buffer(&mut self, force: bool) {
        let a = self.active;
        if self.active_doc().map(|d| d.dirty).unwrap_or(false) && !force {
            self.tui_msg("E37: No write since last change (add ! to override)", true);
            return;
        }
        let closed = self.active_doc().and_then(|d| d.path.clone());
        if a < self.tabs.len() {
            self.close_tab(a, true);
        }
        self.tui.mode = VMode::Normal;
        self.tui.comp = None;
        // :q / :wq leads to the files menu, like leaving nvim into a file manager
        if !self.tabs.iter().any(|t| t.doc().is_some()) || self.tui.screen == Screen::Edit {
            match closed.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)) {
                Some(dir) => {
                    self.load_dir(dir, closed.as_deref());
                    self.tui.screen = Screen::Files;
                }
                None => self.tui_open_files(None),
            }
        }
    }

    /// Ex commands (":w", ":q", ":e file", ":42", ":%s/a/b/g", ...).
    fn ex(&mut self, cmd: &str) {
        if cmd.is_empty() {
            return;
        }
        if let Ok(n) = cmd.parse::<usize>() {
            if let Some(d) = self.active_doc() {
                let cs: Vec<char> = d.text.chars().collect();
                let i = first_non_blank(&cs, idx_of(&cs, n.saturating_sub(1), 0));
                self.set_cursor_anchor(i, i);
            }
            return;
        }
        if cmd.starts_with('%') || cmd.starts_with("s/") || cmd.starts_with("'<,'>s/") {
            self.substitute(cmd);
            return;
        }
        let (name, arg) = match cmd.split_once(' ') {
            Some((a, b)) => (a, b.trim()),
            None => (cmd, ""),
        };
        let bang = name.ends_with('!');
        let name = name.trim_end_matches('!');
        match name {
            "w" | "write" => {
                self.tui_write(Some(arg));
            }
            "wa" | "wall" => {
                self.save_all(false);
                self.tui_msg("All buffers written", false);
            }
            "q" | "quit" | "bd" | "bdelete" | "close" => {
                if self.tui.screen == Screen::Edit && self.active_doc().is_some() {
                    self.tui_close_buffer(bang);
                } else if self.tui.screen == Screen::Files {
                    self.tui.screen = Screen::Home;
                } else {
                    self.tui_quit_app(bang);
                }
            }
            "wq" | "x" | "xit" => {
                if self.active_doc().is_some() {
                    let dirty = self.active_doc().map(|d| d.dirty || name == "wq").unwrap_or(false);
                    if !dirty || self.tui_write(Some(arg)) {
                        self.tui_close_buffer(true);
                    }
                } else {
                    self.tui.screen = Screen::Home;
                }
            }
            "qa" | "qall" | "quitall" => self.tui_quit_app(bang),
            "wqa" | "xa" => {
                self.save_all(false);
                self.tui_quit_app(false);
            }
            "e" | "edit" | "new" | "enew" => {
                if arg.is_empty() {
                    if name == "e" && bang {
                        if let Some(d) = self.active_doc_mut() {
                            d.reload();
                        }
                    } else {
                        self.new_untitled();
                        self.tui.screen = Screen::Edit;
                    }
                    return;
                }
                let base = if self.tui.screen == Screen::Files { self.tui.files.dir.clone() } else { self.active_doc().and_then(|d| d.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf))).or_else(|| self.workspace()).unwrap_or_default() };
                let p = if Path::new(arg).is_absolute() { PathBuf::from(arg) } else { base.join(arg) };
                if p.is_dir() {
                    self.load_dir(p, None);
                    self.tui.screen = Screen::Files;
                    return;
                }
                if !p.exists() {
                    if let Some(parent) = p.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if let Err(e) = std::fs::write(&p, "") {
                        self.tui_msg(format!("E212: Can't open file for writing: {e}"), true);
                        return;
                    }
                    self.explorer.refresh();
                }
                self.tui_open_path(&p);
            }
            "mv" | "move" => self.tui_mv(arg, bang),
            "mkdir" => {
                let p = self.tui.files.dir.join(arg);
                match std::fs::create_dir_all(&p) {
                    Ok(_) => {
                        let dir = self.tui.files.dir.clone();
                        self.load_dir(dir, Some(&p));
                        self.explorer.refresh();
                    }
                    Err(e) => self.tui_msg(e.to_string(), true),
                }
            }
            "cd" => {
                let p = PathBuf::from(arg);
                if p.is_dir() {
                    self.open_folder(&p);
                    self.load_dir(p, None);
                } else {
                    self.tui_msg(format!("E344: Can't find directory \"{arg}\""), true);
                }
            }
            "Ex" | "Explore" | "files" | "E" => self.tui_open_files(None),
            "tree" | "NvimTreeToggle" | "Lex" => {
                self.tui.tree = !self.tui.tree;
                self.tui.tree_focus = self.tui.tree;
            }
            "home" | "dashboard" | "intro" => self.tui.screen = Screen::Home,
            "bn" | "bnext" => self.tui_cycle_buffer(true),
            "bp" | "bprev" | "bprevious" => self.tui_cycle_buffer(false),
            "term" | "terminal" => self.tui_toggle_term(),
            "run" | "make" | "Run" => {
                self.save_all(false);
                self.run();
            }
            "build" => self.pending_cmds.push("java.build".into()),
            "stop" => self.stop_run(),
            "colo" | "colorscheme" | "theme" => {
                if arg.is_empty() {
                    self.open_theme_pick();
                } else if let Some(t) = themes().iter().map(|t| t.name).chain(["IDE theme"]).find(|n| n.eq_ignore_ascii_case(arg)) {
                    self.settings.set("tui.theme", serde_json::json!(t));
                } else {
                    self.tui_msg(format!("E185: Cannot find color scheme '{arg}'"), true);
                }
            }
            "gui" => self.tui_switch_to_gui(),
            "h" | "help" => self.tui.help = true,
            "noh" | "nohlsearch" => self.tui.search.clear(),
            "set" => self.ex_set(arg),
            "u" | "undo" => self.undo(false),
            "red" | "redo" => self.undo(true),
            "tools" => {
                // `:tools` opens the Tools screen, `:tools jdk python` installs right away
                let names: Vec<String> = arg.split_whitespace().map(str::to_string).collect();
                if !names.is_empty() {
                    self.install_from_tab(names, false);
                }
                self.tui_open_tools();
            }
            "update" | "checkupdate" => {
                self.updater.check(&self.ctx.clone(), true);
                self.tui_msg("Looking for a new KavIDE version ...", false);
            }
            "format" | "fmt" => {
                let es = EditorSettings::from(&self.settings);
                let Some(d) = self.active_doc() else { return };
                if crate::format::supported(d.lang) {
                    let t = crate::format::format(&d.text, d.lang, &es.unit(), &es.fmt);
                    if t == d.text {
                        self.tui_msg("Already formatted", false);
                        return;
                    }
                    // the cursor stays on its line
                    let (l, _) = d.line_col(d.sel.1);
                    self.snap();
                    let cs: Vec<char> = t.chars().collect();
                    let c = clamp_normal(&cs, idx_of(&cs, l.min(line_count(&cs) - 1), 0));
                    let c = first_non_blank(&cs, c);
                    self.set_text(t, c);
                    self.tui_msg("Formatted  (settings: Format)", false);
                } else {
                    self.tui_msg("No formatter for this language", true);
                }
            }
            _ => self.tui_msg(format!("E492: Not an editor command: {cmd}"), true),
        }
    }

    fn ex_set(&mut self, arg: &str) {
        let (key, val) = match arg {
            "nu" | "number" => ("editor.lineNumbers", serde_json::json!("on")),
            "nonu" | "nonumber" => ("editor.lineNumbers", serde_json::json!("off")),
            "rnu" | "relativenumber" => ("editor.lineNumbers", serde_json::json!("relative")),
            "nornu" | "norelativenumber" => ("editor.lineNumbers", serde_json::json!("on")),
            "mouse=a" | "mouse" => ("tui.mouse", serde_json::json!(true)),
            "mouse=" | "nomouse" => ("tui.mouse", serde_json::json!(false)),
            _ => {
                if let Some(v) = arg.strip_prefix("ts=").or_else(|| arg.strip_prefix("tabstop=")) {
                    if let Ok(n) = v.parse::<u64>() {
                        self.settings.set("editor.tabSize", serde_json::json!(n));
                    }
                    return;
                }
                if let Some(v) = arg.strip_prefix("guifont=").or_else(|| arg.strip_prefix("fontsize=")) {
                    if let Ok(n) = v.parse::<u64>() {
                        self.settings.set("tui.fontSize", serde_json::json!(n));
                    }
                    return;
                }
                self.tui_msg(format!("E518: Unknown option: {arg}"), true);
                return;
            }
        };
        self.settings.set(key, val);
    }

    fn substitute(&mut self, cmd: &str) {
        // %s/pat/rep/flags   s/pat/rep/flags (current line)   '<,'>s/... (visual lines)
        let Some(d) = self.active_doc() else { return };
        let cs: Vec<char> = d.text.chars().collect();
        let cur = d.sel.1;
        let (a, b) = d.sel;
        let (range, rest) = if let Some(r) = cmd.strip_prefix('%') {
            ((0, cs.len()), r)
        } else if let Some(r) = cmd.strip_prefix("'<,'>") {
            let (s, e) = (a.min(b), a.max(b));
            ((line_start(&cs, s), line_end(&cs, e)), r)
        } else {
            ((line_start(&cs, cur), line_end(&cs, cur)), cmd)
        };
        let Some(rest) = rest.strip_prefix("s/") else { return };
        let parts: Vec<&str> = rest.splitn(3, '/').collect();
        if parts.len() < 2 {
            self.tui_msg("E486: Pattern not found", true);
            return;
        }
        let (pat, rep, flags) = (parts[0], parts[1], parts.get(2).copied().unwrap_or(""));
        let re = match regex::RegexBuilder::new(pat).case_insensitive(flags.contains('i')).build() {
            Ok(r) => r,
            Err(e) => {
                self.tui_msg(format!("E486: {e}"), true);
                return;
            }
        };
        let region: String = cs[range.0..range.1].iter().collect();
        let rep_v = rep.replace("\\n", "\n").replace('&', "$0");
        let mut count = 0;
        let new_region: String = region
            .split('\n')
            .map(|line| {
                let n = re.find_iter(line).count();
                if n == 0 {
                    return line.to_string();
                }
                if flags.contains('g') {
                    count += n;
                    re.replace_all(line, rep_v.as_str()).to_string()
                } else {
                    count += 1;
                    re.replace(line, rep_v.as_str()).to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        if count == 0 {
            self.tui_msg(format!("E486: Pattern not found: {pat}"), true);
            return;
        }
        self.snap();
        let mut out: String = cs[..range.0].iter().collect();
        out.push_str(&new_region);
        out.extend(cs[range.1..].iter());
        let ncs: Vec<char> = out.chars().collect();
        let c = clamp_normal(&ncs, cur.min(ncs.len()));
        self.set_text(out, c);
        self.tui.mode = VMode::Normal;
        self.tui_msg(format!("{count} substitution(s)"), false);
    }

    // ------------------------------------------------------------------ theme picker

    fn open_theme_pick(&mut self) {
        let cur = self.settings.str("tui.theme");
        let names: Vec<&str> = themes().iter().map(|t| t.name).chain(["IDE theme"]).collect();
        let i = names.iter().position(|n| *n == cur).unwrap_or(0);
        self.tui.theme_pick = Some((i, cur));
    }

    fn theme_pick_key(&mut self, k: K) {
        let names: Vec<&str> = themes().iter().map(|t| t.name).chain(["IDE theme"]).collect();
        let Some((mut i, orig)) = self.tui.theme_pick.clone() else { return };
        match k {
            K::Ch('w') | K::Ch('W') | K::Up | K::Ch('k') => i = (i + names.len() - 1) % names.len(),
            K::Ch('s') | K::Ch('S') | K::Down | K::Ch('j') | K::Tab => i = (i + 1) % names.len(),
            K::Ch(' ') | K::Ch('e') | K::Ch('E') | K::Enter | K::Ch('d') => {
                self.tui.theme_pick = None;
                self.settings.set("tui.theme", serde_json::json!(names[i]));
                return;
            }
            K::Esc | K::Ch('a') | K::Ch('q') => {
                self.tui.theme_pick = None;
                self.settings.set("tui.theme", serde_json::json!(orig));
                return;
            }
            _ => return,
        }
        self.tui.theme_pick = Some((i, orig));
        // live preview
        self.settings.set("tui.theme", serde_json::json!(names[i]));
    }

    fn draw_theme_pick(&mut self, g: &mut Grid, th: &TuiTheme, sel: usize) {
        let names: Vec<&str> = themes().iter().map(|t| t.name).chain(["IDE theme"]).collect();
        let all: Vec<TuiTheme> = themes().into_iter().chain([from_ide(&self.theme)]).collect();
        let w = 40.min(g.cols - 2);
        let h = names.len() + 4;
        let x = (g.cols - w) / 2;
        let y = g.rows.saturating_sub(h) / 2;
        g.frame(x, y, w, h, "Theme", th.accent, th.accent, th.panel);
        for (j, n) in names.iter().enumerate() {
            let yy = y + 2 + j;
            if j == sel {
                g.fill(x + 1, yy, w - 2, 1, th.sel);
            }
            g.put(x + 3, yy, n, th.fg, None, x + w - 12);
            // little color swatches
            let t = &all[j];
            for (k, c) in [t.accent, t.accent2, t.syn[3], t.syn[4], t.syn[0]].iter().enumerate() {
                g.set(x + w - 11 + k * 2, yy, '█', *c, None);
            }
        }
        g.put(x + 2, y + h - 1, " W/S · Enter · Esc ", th.dim, None, x + w - 1);
    }

    // ------------------------------------------------------------------ edit screen drawing

    fn draw_edit(&mut self, g: &mut Grid, th: &TuiTheme, now: f64) {
        let (cols, rows) = (g.cols, g.rows);
        let es = EditorSettings::from(&self.settings);
        let tab = es.tab_size.max(1);

        // ---- buffer line (top)
        g.fill(0, 0, cols, 1, th.panel);
        let mut x = g.put(0, 0, " \u{eb2c} KAV ", th.bg, Some(th.accent), cols);
        let docs: Vec<usize> = (0..self.tabs.len()).filter(|i| self.tabs[*i].doc().is_some()).collect();
        for i in docs {
            let t = &self.tabs[i];
            let d = t.doc().unwrap();
            let active = i == self.active;
            let title = t.title();
            let (ic, icol) = icons::file_icon(&title);
            let (fg, bg) = if active { (th.fg, th.bg) } else { (th.dim, th.panel) };
            let start = x;
            x = g.put(x, 0, " ", fg, Some(bg), cols);
            g.set(x, 0, ic.chars().next().unwrap_or(' '), if icol == Color32::TRANSPARENT { fg } else { icol }, Some(bg));
            x += 1;
            x = g.put(x, 0, &format!(" {title} "), fg, Some(bg), cols);
            x = g.put(x, 0, if d.dirty { "● " } else { "  " }, if active { th.accent2 } else { th.dim }, Some(bg), cols);
            if active {
                for xx in start..x {
                    g.set(xx, 0, g.cells[xx].ch, g.cells[xx].fg, Some(bg));
                }
                g.set(start, 0, '▎', th.accent, Some(bg));
            }
            self.tui.hits.push((start, 0, x - start, Hit::Tab(i)));
            if x >= cols {
                break;
            }
        }
        if x < cols {
            self.tui.hits.push((x, 0, cols - x, Hit::Drag));
        }

        // ---- areas
        let status_y = rows - 2;
        let term_on = self.panel_visible && !self.terminals.is_empty();
        // the terminal sits at the bottom or at the right (drag its title bar)
        let term_right = term_on && self.panel_right && cols >= 60;
        let term_h = if term_on && !term_right {
            let auto = (rows / 3).max(6);
            let want = if self.tui.term_rows > 0 { self.tui.term_rows } else { auto };
            want.clamp(4, rows.saturating_sub(8).max(4))
        } else {
            0
        };
        let term_w = if term_right {
            let auto = (cols * 2 / 5).max(30);
            let want = if self.tui.term_cols > 0 { self.tui.term_cols } else { auto };
            want.clamp(24, cols.saturating_sub(24).max(24))
        } else {
            0
        };
        let body_top = 1;
        let body_h = status_y.saturating_sub(body_top + term_h);
        let tree_w = if self.tui.tree && self.workspace().is_some() { (cols / 5).clamp(22, 40).min(cols / 2) } else { 0 };

        // ---- tree
        if tree_w > 0 {
            let trows = self.tree_rows();
            self.tui.tree_sel = self.tui.tree_sel.min(trows.len().saturating_sub(1));
            g.fill(0, body_top, tree_w, body_h, th.panel);
            let root = self.workspace().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_uppercase())).unwrap_or_default();
            g.put(1, body_top, &format!("\u{eaf7} {root}"), if self.tui.tree_focus { th.accent } else { th.dim }, None, tree_w - 1);
            let list_h = body_h.saturating_sub(1);
            let sc = self.tui.tree_sel.saturating_sub(list_h.saturating_sub(3));
            let active_path = self.active_doc().and_then(|d| d.path.clone());
            for (j, (depth, name, is_dir, p)) in trows.iter().enumerate().skip(sc).take(list_h) {
                let y = body_top + 1 + j - sc;
                let sel = self.tui.tree_focus && j == self.tui.tree_sel;
                if sel {
                    g.fill(0, y, tree_w, 1, th.sel);
                } else if active_path.as_deref() == Some(p.as_path()) {
                    g.fill(0, y, tree_w, 1, th.cursorline);
                }
                let mut xx = 1 + depth * 2;
                if *is_dir {
                    let open = self.tui.tree_open.contains(p);
                    g.set(xx, y, if open { '\u{eab4}' } else { '\u{eab6}' }, th.dim, None);
                    g.set(xx + 2, y, if open { '\u{eaf7}' } else { '\u{ea83}' }, th.accent, None);
                    xx += 4;
                    g.put(xx, y, name, th.fg, None, tree_w - 1);
                } else {
                    let (ic, icol) = icons::file_icon(name);
                    g.set(xx + 2, y, ic.chars().next().unwrap_or(' '), if icol == Color32::TRANSPARENT { th.dim } else { icol }, None);
                    xx += 4;
                    let dirty = self.tabs.iter().any(|t| t.path() == Some(p) && t.doc().map(|d| d.dirty).unwrap_or(false));
                    let e = g.put(xx, y, name, th.fg, None, tree_w - 1);
                    if dirty {
                        g.set(e + 1, y, '●', th.accent2, None);
                    }
                }
                self.tui.hits.push((0, y, tree_w, Hit::Tree(j)));
            }
            for y in body_top..body_top + body_h {
                g.set(tree_w, y, '│', th.border, Some(th.bg));
            }
        }

        // ---- editor
        let ex = if tree_w > 0 { tree_w + 1 } else { 0 };
        let ew = cols.saturating_sub(ex + term_w);
        let have_doc = self.active_doc().is_some();
        if have_doc {
            self.draw_buffer(g, th, ex, body_top, ew, body_h, tab, &es);
        } else {
            let msg = "No buffer.  Space f: files   :e name: new file   Esc: main menu";
            g.put(ex + ew.saturating_sub(msg.len()) / 2, body_top + body_h / 2, msg, th.dim, None, cols);
        }

        // ---- terminal pane (bottom: title bar on top; right: border on the left)
        if term_h > 0 || term_w > 0 {
            let (px, ty, pw, ph) = if term_w > 0 { (cols - term_w, body_top, term_w, status_y - body_top) } else { (0, body_top + body_h, cols, term_h) };
            let line_col = if self.tui.term_focus || self.tui.term_drag { th.accent } else { th.border };
            let (cx0, cw) = if term_w > 0 { (px + 1, pw - 1) } else { (px, pw) };
            if term_w > 0 {
                for y in ty..ty + ph {
                    g.set(px, y, '│', line_col, Some(th.bg));
                }
            }
            for xx in cx0..cx0 + cw {
                g.set(xx, ty, '─', line_col, Some(th.bg));
            }
            let at = self.active_term.min(self.terminals.len() - 1);
            let back = self.terminals[at].scrolled();
            let hint = if self.tui.term_drag {
                "· release to place".to_string()
            } else if back > 0 {
                format!("· ↑ {back} lines (wheel / Shift+PgDn)")
            } else if self.tui.term_focus {
                "· drag me · Alt+T hides".to_string()
            } else {
                "· click or Alt+T".to_string()
            };
            let title = format!(" \u{ea85} TERMINAL {hint} ");
            g.put(cx0 + 2, ty, &title, if self.tui.term_focus || self.tui.term_drag { th.accent } else { th.dim }, None, cx0 + cw);
            self.tui.hits.push((px, ty, pw, Hit::TermBar));
            let ih = ph - 1;
            let t = &mut self.terminals[at];
            let (cells, (cr, cc)) = t.cells(ih as u16, cw as u16, &self.theme);
            for (r, row) in cells.iter().enumerate() {
                for (c, (s, fg, bg, _)) in row.iter().enumerate() {
                    let ch = s.chars().next().unwrap_or(' ');
                    let bgc = if *bg == self.theme.c("terminal.background") { th.bg } else { *bg };
                    let fgc = if *fg == self.theme.c("terminal.foreground") { th.fg } else { *fg };
                    g.set(cx0 + c, ty + 1 + r, ch, fgc, Some(bgc));
                }
                self.tui.hits.push((cx0, ty + 1 + r, cw, Hit::Term));
            }
            if self.tui.term_focus && back == 0 && (now * 2.0) as i64 % 2 == 0 {
                let (x0, y0) = (cx0 + cc as usize, ty + 1 + cr as usize);
                if x0 < cols && y0 < status_y {
                    let c = g.cells[y0 * cols + x0];
                    g.set(x0, y0, c.ch, th.bg, Some(th.fg));
                }
            }
            if self.tui.term_focus {
                self.ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }

        // ---- status line
        self.draw_statusline(g, th, status_y);
        // ---- command line
        self.draw_cmdline(g, th, rows - 1);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_buffer(&mut self, g: &mut Grid, th: &TuiTheme, ex: usize, ey: usize, ew: usize, eh: usize, tab: usize, es: &EditorSettings) {
        let Some(d) = self.active_doc() else { return };
        let id = d.id;
        let rev = d.rev;
        let text = d.text.clone();
        let lang = d.lang;
        let (anchor, cur) = d.sel;
        let diags = d.diags.clone();
        let cs: Vec<char> = text.chars().collect();
        let (cl, _) = line_col(&cs, cur);
        let total = line_count(&cs);
        let digits = total.to_string().len().max(3);
        let numbers = self.settings.str("editor.lineNumbers");
        let gutter = if numbers == "off" { 2 } else { digits + 3 };
        // scroll so that the cursor stays visible (scrolloff 4)
        let so = 4.min(eh / 3);
        let top = self.tui.scroll.get(&id).copied().unwrap_or(0);
        let mut top = top.min(total.saturating_sub(1));
        if cl < top + so {
            top = cl.saturating_sub(so);
        }
        if cl + so >= top + eh {
            top = (cl + so + 1).saturating_sub(eh);
        }
        self.tui.scroll.insert(id, top);
        self.tui.ed_geo = EdGeo { x: ex, y: ey, w: ew, h: eh, gutter, top };

        // highlight spans (cached per revision)
        if self.tui.hl.0 != id || self.tui.hl.1 != rev {
            self.tui.hl = (id, rev, crate::highlight::highlight(&text, lang, false));
        }
        let spans = &self.tui.hl.2;
        // byte starts of lines
        let mut starts = vec![0usize];
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                starts.push(i + 1);
            }
        }
        // char starts of lines
        let mut cstarts = vec![0usize];
        for (i, c) in cs.iter().enumerate() {
            if *c == '\n' {
                cstarts.push(i + 1);
            }
        }
        let insel = self.tui.mode == VMode::Insert && anchor != cur;
        let visual = matches!(self.tui.mode, VMode::Visual | VMode::VisualLine) || insel;
        let (vs, ve) = (anchor.min(cur), if insel { anchor.max(cur) - 1 } else { anchor.max(cur) });
        let (vs, ve) = if self.tui.mode == VMode::VisualLine { (line_start(&cs, vs), line_end(&cs, ve)) } else { (vs, ve) };
        let search: Vec<char> = self.tui.search.chars().collect();
        let insert = self.tui.mode == VMode::Insert;
        let focused = !self.tui.term_focus && !self.tui.tree_focus;
        let mut si = 0usize;
        for row in 0..eh {
            let l = top + row;
            let y = ey + row;
            if l >= total {
                g.set(ex + gutter - 2, y, '~', th.border, None);
                continue;
            }
            let is_cur = l == cl;
            if is_cur && !visual {
                g.fill(ex, y, ew, 1, th.cursorline);
            }
            // gutter: sign + number
            let ld: Vec<&crate::java::Diag> = diags.iter().filter(|dg| dg.line == l + 1).collect();
            if let Some(dg) = ld.iter().min_by_key(|dg| if dg.severity == Severity::Error { 0 } else { 1 }) {
                let (ic, col) = if dg.severity == Severity::Error { ('\u{ea87}', th.err) } else { ('\u{ea6c}', th.warn) };
                g.set(ex, y, ic, col, None);
            }
            if numbers != "off" {
                let num = if numbers == "relative" && !is_cur { (l as isize - cl as isize).unsigned_abs().to_string() } else { (l + 1).to_string() };
                let nx = ex + gutter - 1 - num.len();
                g.put(nx, y, &num, if is_cur { th.accent } else { th.dim }, None, ex + gutter);
            }
            // text
            let cstart = cstarts[l];
            let cend = cstarts.get(l + 1).map(|v| v - 1).unwrap_or(cs.len());
            let mut b = starts[l];
            let mut col = 0usize;
            let tx = ex + gutter;
            let maxx = ex + ew;
            let hs = 0usize;
            for (k, ch) in cs[cstart..cend].iter().enumerate() {
                let ci = cstart + k;
                while si < spans.len() && spans[si].end <= b {
                    si += 1;
                }
                // spans are sorted; a later line may need to rewind
                if si > 0 && si < spans.len() && spans[si].start > b {
                    while si > 0 && spans[si - 1].end > b {
                        si -= 1;
                    }
                }
                let fgc = if si < spans.len() && spans[si].start <= b && b < spans[si].end { syn_color(th, spans[si].tok) } else { th.fg };
                let w = if *ch == '\t' { (col / tab + 1) * tab - col } else { 1 };
                let in_vis = visual && ci >= vs && ci <= ve;
                let in_search = !search.is_empty() && ci + search.len() <= cs.len() && (0..search.len()).all(|q| cs[ci + q].to_lowercase().eq(search[q].to_lowercase()));
                for q in 0..w {
                    let xx = tx + col + q;
                    if col + q >= hs && xx < maxx {
                        let c = if *ch == '\t' { ' ' } else { *ch };
                        let bg = if in_vis { Some(th.sel) } else { None };
                        g.set(xx, y, c, fgc, bg);
                    }
                }
                if in_search {
                    for q in 0..search.len() {
                        let xx = tx + col + q;
                        if xx < maxx {
                            g.bg(xx, y, th.command.gamma_multiply(0.35));
                        }
                    }
                }
                col += w;
                b += ch.len_utf8();
            }
            if visual && cend >= vs && cend <= ve && cend < cs.len() {
                g.bg(tx + col, y, th.sel);
            }
            // diagnostics as virtual text at the end of the line
            if let Some(dg) = ld.first() {
                let col_c = if dg.severity == Severity::Error { th.err } else { th.warn };
                let msg = format!("  ■ {}", dg.message.lines().next().unwrap_or(""));
                g.put(tx + col + 1, y, &msg, col_c.gamma_multiply(0.85), None, maxx);
            }
        }
        // block cursor (normal / visual)
        if focused && !insert {
            let dc = disp_col(&cs, cur, tab);
            let (x0, y0) = (ex + gutter + dc, ey + cl.saturating_sub(top));
            if x0 < ex + ew && y0 < ey + eh && cl >= top {
                let c = g.cells[y0 * g.cols + x0];
                let col = match self.tui.mode {
                    VMode::Visual | VMode::VisualLine => th.visual,
                    _ => th.fg,
                };
                g.set(x0, y0, if c.ch == ' ' { ' ' } else { c.ch }, th.bg, Some(col));
            }
        }
        // completion popup
        if insert {
            if let Some((_, items, sel)) = self.tui.comp.clone() {
                let dc = disp_col(&cs, cur, tab);
                let (cx, cy) = (ex + gutter + dc, ey + cl.saturating_sub(top));
                let n = items.len().min(10);
                let w = items.iter().take(50).map(|i| i.label.chars().count() + i.detail.chars().count().min(30) + 6).max().unwrap_or(20).clamp(20, 70).min(g.cols - 2);
                let h = n + 2;
                let below = cy + 1 + h <= g.rows - 2;
                let py = if below { cy + 1 } else { cy.saturating_sub(h) };
                let px = cx.saturating_sub(3).min(g.cols - w);
                g.frame(px, py, w, h, "", th.border, th.dim, th.panel);
                let first = sel.saturating_sub(n - 1);
                for (j, it) in items.iter().enumerate().skip(first).take(n) {
                    let yy = py + 1 + j - first;
                    let selected = j == sel;
                    if selected {
                        g.fill(px + 1, yy, w - 2, 1, th.sel);
                    }
                    g.set(px + 2, yy, it.kind.icon().chars().next().unwrap_or(' '), it.kind.color(), None);
                    let e = g.put(px + 4, yy, &it.label, if selected { th.fg } else { th.fg }, None, px + w - 1);
                    let det: String = it.detail.chars().take(30).collect();
                    if e + det.len() + 2 < px + w - 1 {
                        g.put(px + w - 2 - det.chars().count(), yy, &det, th.dim, None, px + w - 1);
                    }
                }
            }
        }
    }

    fn draw_statusline(&mut self, g: &mut Grid, th: &TuiTheme, y: usize) {
        let cols = g.cols;
        g.fill(0, y, cols, 1, th.panel);
        let (mode, mcol) = if self.tui.term_focus {
            ("TERMINAL", th.command)
        } else if self.tui.tree_focus && self.tui.tree {
            ("TREE", th.accent2)
        } else {
            match self.tui.mode {
                VMode::Normal => ("NORMAL", th.normal),
                VMode::Insert if !self.vim() => ("EDIT", th.insert),
                VMode::Insert => ("INSERT", th.insert),
                VMode::Visual => ("VISUAL", th.visual),
                VMode::VisualLine => ("V-LINE", th.visual),
                VMode::Command => ("COMMAND", th.command),
                VMode::Search => ("SEARCH", th.command),
            }
        };
        let mut x = g.put(0, y, &format!(" {mode} "), th.bg, Some(mcol), cols);
        let mid = crate::workbench::mix(th.panel, th.fg, 0.08);
        g.set(x, y, '▌', mcol, Some(mid));
        x += 1;
        if let Some(d) = self.active_doc() {
            let title = d.title();
            let (ic, icol) = icons::file_icon(&title);
            g.set(x + 1, y, ic.chars().next().unwrap_or(' '), if icol == Color32::TRANSPARENT { th.fg } else { icol }, Some(mid));
            g.set(x, y, ' ', th.fg, Some(mid));
            let label = format!(" {title}{} ", if d.dirty { " [+]" } else { "" });
            x = g.put(x + 2, y, &label, th.fg, Some(mid), cols);
            let errs = d.diags.iter().filter(|d| d.severity == Severity::Error).count();
            let warns = d.diags.len() - errs;
            x += 1;
            if errs > 0 {
                x = g.put(x, y, &format!("\u{ea87} {errs} "), th.err, None, cols);
            }
            if warns > 0 {
                x = g.put(x, y, &format!("\u{ea6c} {warns} "), th.warn, None, cols);
            }
        }
        if self.program_running() {
            g.put(x + 1, y, "\u{ead7} running  Alt+X stops", th.command, None, cols);
        }
        // right side
        let mut right = String::new();
        if !self.tui.pending.is_empty() || !self.tui.count.is_empty() {
            right.push_str(&format!("{}{}   ", self.tui.count, self.tui.pending));
        }
        if let Some(d) = self.active_doc() {
            let cs: Vec<char> = d.text.chars().collect();
            let (l, c) = line_col(&cs, d.sel.1);
            let total = line_count(&cs);
            let pct = if total <= 1 { "All".to_string() } else { format!("{}%", (l * 100) / (total - 1).max(1)) };
            let lang = d.lang.name.to_lowercase();
            let seg = format!(" {lang} │ {} │ {pct} ", d.eol_label().to_lowercase());
            let pos = format!(" {}:{} ", l + 1, c + 1);
            let pw = pos.chars().count();
            let sw = seg.chars().count();
            let rx = cols.saturating_sub(pw);
            g.put(rx, y, &pos, th.bg, Some(mcol), cols);
            g.set(rx.saturating_sub(1), y, '▐', mcol, Some(mid));
            let sx = rx.saturating_sub(sw + 1);
            g.put(sx, y, &seg, th.fg, Some(mid), rx.saturating_sub(1));
            let rw = right.chars().count();
            g.put(sx.saturating_sub(rw + 1), y, &right, th.command, None, sx);
        }
    }

    fn draw_cmdline(&mut self, g: &mut Grid, th: &TuiTheme, y: usize) {
        let cols = g.cols;
        match self.tui.mode {
            VMode::Command | VMode::Search => {
                let p = if self.tui.mode == VMode::Command { ":" } else { "/" };
                let x = g.put(0, y, p, th.fg, None, cols);
                let e = g.put(x, y, &self.tui.cmd.clone(), th.fg, None, cols);
                g.set(e, y, ' ', th.bg, Some(th.fg));
            }
            _ => {
                if let Some((m, err)) = self.tui.msg.clone() {
                    g.put(0, y, &m, if err { th.err } else { th.fg }, None, cols);
                } else if self.tui.mode == VMode::Insert && !self.vim() {
                    let hint = "Ctrl+S save  ·  Ctrl+Z/Y undo/redo  ·  Ctrl+F find  ·  Ctrl+P command  ·  Ctrl+W close  ·  Ctrl+E files  ·  Alt+F format  ·  Alt+R run  ·  Esc menu  ·  Alt+H help";
                    g.put(0, y, hint, th.dim, None, cols);
                } else if self.tui.mode == VMode::Insert {
                    g.put(0, y, "-- INSERT --", th.dim, None, cols);
                } else if matches!(self.tui.mode, VMode::Visual | VMode::VisualLine) {
                    g.put(0, y, if self.tui.mode == VMode::Visual { "-- VISUAL --" } else { "-- VISUAL LINE --" }, th.dim, None, cols);
                } else {
                    let hint = ":w save  ·  :q close  ·  Ctrl+E files  ·  Ctrl+A/D tabs  ·  Space e tree  ·  Alt+R run  ·  Alt+H help";
                    g.put(0, y, hint, th.dim, None, cols);
                }
            }
        }
    }

    // ------------------------------------------------------------------ mouse

    #[allow(clippy::too_many_arguments)]
    fn tui_mouse(&mut self, ctx: &egui::Context, resp: &egui::Response, o: Pos2, cw: f32, ch: f32, cols: usize, rows: usize) {
        let mouse = self.settings.bool("tui.mouse");
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let cx = ((pos.x - o.x) / cw).floor();
        let cy = ((pos.y - o.y) / ch).floor();
        if cx < 0.0 || cy < 0.0 {
            return;
        }
        let (cx, cy) = ((cx as usize).min(cols - 1), (cy as usize).min(rows - 1));
        let hit = self.tui.hits.iter().rev().find(|(x, y, w, _)| *y == cy && cx >= *x && cx < x + w).map(|h| h.3.clone());
        let hit = if self.tui.prompt.is_some() && !matches!(hit, Some(Hit::Gui | Hit::Min | Hit::Max | Hit::Close)) { None } else { hit };
        // window buttons and the panic button work even with the mouse "off"
        if resp.clicked() || resp.double_clicked() {
            match hit {
                Some(Hit::Gui) => {
                    self.tui_switch_to_gui();
                    return;
                }
                Some(Hit::Min) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    return;
                }
                Some(Hit::Max) => {
                    let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!m));
                    return;
                }
                Some(Hit::Close) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                _ => {}
            }
        }
        if matches!(hit, Some(Hit::Drag)) {
            if resp.double_clicked() {
                let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!m));
            } else if resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            return;
        }
        if !mouse {
            return;
        }
        // drag the terminal's title bar: up/down = height, into the right part = dock right
        if self.tui.term_drag || (matches!(hit, Some(Hit::TermBar)) && resp.drag_started_by(egui::PointerButton::Primary)) {
            self.tui.term_drag = !resp.drag_stopped();
            let status_y = rows.saturating_sub(2);
            let in_right = cx * 10 >= cols * 6;
            let in_low = cy * 10 >= rows * 6;
            if self.panel_right {
                if in_low && !in_right {
                    self.panel_right = false;
                    self.tui.term_rows = status_y.saturating_sub(cy).max(4);
                } else {
                    self.tui.term_cols = cols.saturating_sub(cx).max(24);
                }
            } else if in_right && !in_low {
                self.panel_right = true;
                self.tui.term_cols = cols.saturating_sub(cx).max(24);
            } else {
                self.tui.term_rows = status_y.saturating_sub(cy).max(4);
            }
            self.tui.term_focus = true;
            if !self.tui.term_drag {
                self.save_session();
            }
            return;
        }
        // wheel over the terminal scrolls its history
        let wheel = ctx.input(|i| i.raw_scroll_delta.y);
        if wheel.abs() > 0.5 && matches!(hit, Some(Hit::Term) | Some(Hit::TermBar)) {
            let at = self.active_term.min(self.terminals.len().saturating_sub(1));
            if let Some(t) = self.terminals.get_mut(at) {
                t.scroll_by(if wheel > 0.0 { 3 } else { -3 });
            }
            return;
        }
        if wheel.abs() > 0.5 && self.tui.screen == Screen::Edit {
            if let Some(id) = self.cur_doc_id() {
                let g = self.tui.ed_geo;
                let lines = (wheel / ch).round().abs().max(1.0) as usize * 1;
                let lines = lines.max(3);
                let cs = self.chars();
                let total = line_count(&cs);
                let top = self.tui.scroll.get(&id).copied().unwrap_or(0);
                let ntop = if wheel > 0.0 { top.saturating_sub(lines) } else { (top + lines).min(total.saturating_sub(1)) };
                self.tui.scroll.insert(id, ntop);
                // keep the cursor inside the view (like nvim)
                let (cl, _) = line_col(&cs, self.cursor());
                let so = 4.min(g.h / 3);
                let lo = ntop + so;
                let hi = (ntop + g.h).saturating_sub(so + 1);
                if cl < lo || cl > hi {
                    let nl = cl.clamp(lo, hi.max(lo)).min(total - 1);
                    let i = clamp_normal(&cs, idx_of(&cs, nl, 0));
                    if matches!(self.tui.mode, VMode::Visual | VMode::VisualLine) { self.set_cursor(i) } else { self.set_cursor_anchor(i, i) }
                }
            }
        }
        let clicked = resp.clicked() || resp.double_clicked();
        match hit {
            Some(Hit::Tab(i)) if clicked => {
                self.set_active(i);
                self.tui.mode = VMode::Normal;
            }
            Some(Hit::Home(i)) => {
                self.tui.home_sel = i;
                self.tui.home_menu = true;
                if clicked {
                    self.home_activate(i);
                }
            }
            Some(Hit::Tool(i)) => {
                self.tools_ui.cursor = i;
                if clicked {
                    if let Some(t) = crate::tools::TOOLS.get(i) {
                        self.tools_ui.toggle(t.id);
                    }
                }
            }
            Some(Hit::HomeProj(i)) => {
                self.tui.proj_sel = i;
                self.tui.home_menu = false;
                if clicked {
                    if let Some((p, _, _)) = self.home_projects().get(i).cloned() {
                        self.tui_open_project_at(&p);
                    }
                }
            }
            Some(Hit::File(i)) => {
                if resp.hovered() && ctx.input(|i| i.pointer.delta().length() > 0.0) {
                    self.tui.files.sel = i;
                }
                if clicked {
                    self.tui.files.sel = i;
                    self.files_activate();
                }
            }
            Some(Hit::Tree(j)) if clicked => {
                let sc = 0;
                let _ = sc;
                self.tui.tree_focus = true;
                self.tui.term_focus = false;
                let rows_t = self.tree_rows();
                let list_h = self.tui.ed_geo.h.saturating_sub(1);
                let first = self.tui.tree_sel.saturating_sub(list_h.saturating_sub(3));
                let _ = first;
                if j < rows_t.len() {
                    self.tui.tree_sel = j;
                    self.tree_key(K::Enter);
                }
            }
            Some(Hit::Outline(j)) if clicked => {
                self.tui.files.outline_focus = true;
                self.tui.files.outline_sel = j;
                if let (Some(p), Some(e)) = (self.tui.files.outline_for.clone(), self.tui.files.outline.get(j).cloned()) {
                    self.tui_open_at_line(&p, e.4);
                }
            }
            Some(Hit::Term) | Some(Hit::TermBar) if clicked => {
                self.tui.term_focus = true;
                self.tui.tree_focus = false;
            }
            _ => {
                if self.tui.screen != Screen::Edit {
                    return;
                }
                let g = self.tui.ed_geo;
                let inside = cx >= g.x && cx < g.x + g.w && cy >= g.y && cy < g.y + g.h;
                if !inside {
                    return;
                }
                let press = resp.drag_started() || clicked;
                if press {
                    self.tui.term_focus = false;
                    self.tui.tree_focus = false;
                    if self.tui.mode == VMode::Command || self.tui.mode == VMode::Search {
                        self.tui.mode = VMode::Normal;
                    }
                }
                if !(press || (resp.dragged() && self.tui.dragging)) {
                    return;
                }
                let cs = self.chars();
                let tab = EditorSettings::from(&self.settings).tab_size.max(1);
                let line = (g.top + cy - g.y).min(line_count(&cs) - 1);
                let dcol = cx.saturating_sub(g.x + g.gutter);
                let i = idx_at_disp(&cs, line, dcol, tab);
                let vim = self.vim();
                if !vim {
                    // write mode: mouse works like in any editor
                    self.tui.mode = VMode::Insert;
                    if resp.double_clicked() {
                        self.set_cursor_anchor(i, i);
                        if let Some((a, b)) = self.text_object('w', false) {
                            self.set_cursor_anchor(a, b);
                        }
                    } else if resp.drag_started() {
                        // the drag is only detected after the pointer moved: anchor where it was pressed
                        self.tui.dragging = true;
                        let a = ctx.input(|inp| inp.pointer.press_origin()).map(|p0| {
                            let px = (((p0.x - o.x) / cw).floor().max(0.0) as usize).min(cols - 1);
                            let py = (((p0.y - o.y) / ch).floor().max(0.0) as usize).min(rows - 1).clamp(g.y, g.y + g.h - 1);
                            let l = (g.top + py - g.y).min(line_count(&cs) - 1);
                            idx_at_disp(&cs, l, px.saturating_sub(g.x + g.gutter), tab)
                        });
                        self.set_cursor_anchor(a.unwrap_or(i), i);
                    } else if resp.dragged() && self.tui.dragging {
                        let a = self.active_doc().map(|d| d.sel.0).unwrap_or(i);
                        self.set_cursor_anchor(a, i);
                    } else if clicked {
                        self.set_cursor_anchor(i, i);
                        self.tui.want_col = None;
                    }
                    self.tui.comp = None;
                    if resp.drag_stopped() {
                        self.tui.dragging = false;
                    }
                    return;
                }
                if resp.double_clicked() {
                    self.set_cursor_anchor(i, i);
                    if let Some((a, b)) = self.text_object('w', false) {
                        self.tui.mode = VMode::Visual;
                        self.set_cursor_anchor(a, b.saturating_sub(1).max(a));
                    }
                    return;
                }
                if resp.drag_started() {
                    self.tui.dragging = true;
                    if self.tui.mode == VMode::Insert {
                        self.leave_insert();
                    }
                    self.tui.mode = VMode::Normal;
                    let i = clamp_normal(&cs, i);
                    self.set_cursor_anchor(i, i);
                } else if resp.dragged() && self.tui.dragging {
                    let a = self.active_doc().map(|d| d.sel.0).unwrap_or(i);
                    if i != a {
                        if self.tui.mode != VMode::Visual {
                            self.tui.mode = VMode::Visual;
                        }
                        self.set_cursor_anchor(a, clamp_normal(&cs, i));
                    }
                } else if clicked {
                    if matches!(self.tui.mode, VMode::Visual | VMode::VisualLine) {
                        self.tui.mode = VMode::Normal;
                    }
                    let i = if self.tui.mode == VMode::Insert { i } else { clamp_normal(&cs, i) };
                    self.set_cursor_anchor(i, i);
                    self.tui.want_col = None;
                }
            }
        }
        if resp.drag_stopped() {
            self.tui.dragging = false;
        }
    }
}

impl TuiState {
    fn filter_lower(&self) -> String {
        self.files.filter.to_lowercase()
    }
}

/// An outline entry: (depth, kind, name, detail, line).
pub type OutlineEntry = (usize, &'static str, String, String, usize);

fn line_of_char(cs: &[char], i: usize) -> usize {
    cs[..i.min(cs.len())].iter().filter(|c| **c == '\n').count()
}

/// Classes, methods and constructors of a Java source (fields are left out).
pub fn outline_of(text: &str) -> Vec<OutlineEntry> {
    let cs: Vec<char> = text.chars().collect();
    crate::java::parse_source(text)
        .symbols
        .into_iter()
        .map(|s| (s.depth, s.kind, s.name, s.detail, line_of_char(&cs, s.start)))
        .collect()
}

/// Ctrl+Right like VS Code: skip spaces on this line, then to the end of the next word
/// (a run of letters/digits, or a run of punctuation). At the end of a line: next line.
pub fn word_right_vsc(cs: &[char], mut i: usize) -> usize {
    let n = cs.len();
    if i >= n {
        return n;
    }
    if cs[i] == '\n' {
        i += 1;
    }
    while i < n && (cs[i] == ' ' || cs[i] == '\t' || cs[i] == '\r') {
        i += 1;
    }
    if i >= n || cs[i] == '\n' {
        return i;
    }
    // a single separator followed by a word (".out") counts as part of that word, like in VS Code
    if cls(cs[i]) == 2 && i + 1 < n && cls(cs[i + 1]) == 1 {
        i += 1;
    }
    let c0 = cls(cs[i]);
    while i < n && cs[i] != '\n' && cls(cs[i]) == c0 {
        i += 1;
    }
    i
}

/// Ctrl+Left like VS Code: skip spaces backwards on this line, then to the start of the word.
/// At the start of a line: end of the previous line.
pub fn word_left_vsc(cs: &[char], mut i: usize) -> usize {
    i = i.min(cs.len());
    if i == 0 {
        return 0;
    }
    if cs[i - 1] == '\n' {
        return i - 1;
    }
    while i > 0 && (cs[i - 1] == ' ' || cs[i - 1] == '\t' || cs[i - 1] == '\r') {
        i -= 1;
    }
    if i == 0 || cs[i - 1] == '\n' {
        return i;
    }
    // a single separator after a word ("out.") is skipped together with that word
    if cls(cs[i - 1]) == 2 && i >= 2 && cls(cs[i - 2]) == 1 {
        i -= 1;
    }
    let c0 = cls(cs[i - 1]);
    while i > 0 && cs[i - 1] != '\n' && cls(cs[i - 1]) == c0 {
        i -= 1;
    }
    i
}


fn match_bracket(cs: &[char], i: usize) -> Option<usize> {
    let c = *cs.get(i)?;
    let (o, cl, fwd) = match c {
        '(' => ('(', ')', true),
        '[' => ('[', ']', true),
        '{' => ('{', '}', true),
        ')' => ('(', ')', false),
        ']' => ('[', ']', false),
        '}' => ('{', '}', false),
        _ => return None,
    };
    let mut depth = 0i32;
    if fwd {
        for (j, ch) in cs.iter().enumerate().skip(i) {
            if *ch == o {
                depth += 1;
            } else if *ch == cl {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
        }
    } else {
        let mut j = i + 1;
        while j > 0 {
            j -= 1;
            if cs[j] == cl {
                depth += 1;
            } else if cs[j] == o {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
        }
    }
    None
}

fn draw_help(g: &mut Grid, th: &TuiTheme) {
    let lines: &[(&str, &str)] = &[
        ("MENUS", ""),
        ("W/S  ↑/↓", "move"),
        ("A/D  ←/→", "back / into"),
        ("Space E Enter", "select"),
        ("Esc", "main menu (from anywhere; again: back to the editor)"),
        ("EDITOR (nvim)", ""),
        ("i a o I A O", "insert"),
        ("Esc", "back to normal mode"),
        ("h j k l w b e 0 $ gg G", "move"),
        ("d c y + motion, dd yy", "delete / change / yank"),
        ("x p P u Ctrl+R", "edit, paste, undo, redo"),
        ("v V", "visual / visual line"),
        ("/ n N *", "search"),
        (":w :q :wq :e name :42", "commands"),
        (":%s/a/b/g", "replace"),
        (":mv A.java game/", "move / rename (Linux paths, ~/ = project)"),
        ("Space e / f / t / r", "tree on/off / files / terminal / run"),
        ("q (in tree)", "close the tree"),
        ("Ctrl+Space", "completion (insert mode)"),
        ("GLOBAL", ""),
        ("Alt+R  Alt+X", "run / stop"),
        ("Alt+T  Alt+B", "terminal / tree"),
        ("Alt+←↑→↓", "focus tree / editor / terminal"),
        ("Alt+Shift+P", "terminal right / bottom (or drag it)"),
        ("Ctrl+A/D  gT gt", "previous / next tab"),
        ("Ctrl+←/→  Shift", "jump words / select"),
        ("Ctrl+↑/↓", "jump 5 lines up / down"),
        ("Alt+F", "format / clean up the file (:format)"),
        ("Ctrl+W", "close tab (→ files when it was the last)"),
        ("Ctrl+E", "files explorer on/off (file stays open)"),
        ("c (files)", "duplicate file: Name-copy / MainCopy.java"),
        ("Alt+C  :colo name", "theme"),
        ("Alt+Shift+M  :gui", "back to the GUI"),
        ("Mouse", "click, drag, wheel, Ctrl+C/V (optional)"),
    ];
    let w = 74.min(g.cols - 2);
    let h = (lines.len() + 4).min(g.rows - 2);
    let x = (g.cols - w) / 2;
    let y = g.rows.saturating_sub(h) / 2;
    g.frame(x, y, w, h, "Keys", th.accent, th.accent, th.panel);
    for (j, (k, v)) in lines.iter().enumerate().take(h - 4) {
        let yy = y + 2 + j;
        if v.is_empty() {
            g.put(x + 3, yy, k, th.accent2, None, x + w - 1);
        } else {
            g.put(x + 5, yy, k, th.command, None, x + 30);
            g.put(x + 31, yy, v, th.fg, None, x + w - 1);
        }
    }
    g.put(x + 2, y + h - 1, " Esc closes ", th.dim, None, x + w - 1);
}


/// One-line text editing for the TUI popups. True when the key was used.
fn edit_text(s: &mut String, cur: &mut usize, k: K) -> bool {
    let mut cs: Vec<char> = s.chars().collect();
    *cur = (*cur).min(cs.len());
    match k {
        K::Ch(c) => {
            cs.insert(*cur, c);
            *cur += 1;
        }
        K::Bs if *cur > 0 => {
            *cur -= 1;
            cs.remove(*cur);
        }
        K::Ctrl('⌫') => {
            let st = word_left_vsc(&cs, *cur);
            cs.drain(st..*cur);
            *cur = st;
        }
        K::Del if *cur < cs.len() => {
            cs.remove(*cur);
        }
        K::Left => *cur = cur.saturating_sub(1),
        K::Right => *cur = (*cur + 1).min(cs.len()),
        K::Home => *cur = 0,
        K::End => *cur = cs.len(),
        _ => return false,
    }
    *s = cs.into_iter().collect();
    true
}

/// A one-line input field (scrolls to keep the cursor visible).
#[allow(clippy::too_many_arguments)]
fn draw_field(g: &mut Grid, th: &TuiTheme, x: usize, y: usize, w: usize, text: &str, cur: usize, active: bool, placeholder: &str) {
    g.fill(x, y, w, 1, th.bg);
    let cs: Vec<char> = text.chars().collect();
    let cur = cur.min(cs.len());
    let room = w.saturating_sub(3);
    let first = if active { cur.saturating_sub(room) } else { 0 };
    for (j, c) in cs.iter().enumerate().skip(first).take(room + 1) {
        g.set(x + 1 + j - first, y, *c, th.fg, Some(th.bg));
    }
    if cs.is_empty() && !placeholder.is_empty() {
        g.put(x + 1, y, placeholder, th.dim, Some(th.bg), x + w);
    }
    if active {
        g.set(x + 1 + cur - first, y, cs.get(cur).copied().unwrap_or(' '), th.bg, Some(th.accent));
    }
}
