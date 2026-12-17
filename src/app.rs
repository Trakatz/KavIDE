//! Application state and logic (commands, files, Java service, run, session).

use crate::commands::{self, Keybindings};
use crate::document::Document;
use crate::editor::{self, EditorSettings};
use crate::explorer::{self, Explorer};
use crate::java::{self, ClassInfo, Diag, JavaIndex, JavaService, ServiceEvent, Severity, SourceInfo};
use crate::palette::{self, Mode, PItem, Palette};
use crate::search::Search;
use crate::settings::Settings;
use crate::settings_ui;
use crate::terminal::{self, Terminal};
use crate::theme::{self, Theme};
use crate::{fonts, highlight, icons, paths};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

#[derive(Default)]
pub struct Cheatsheet {
    pub overlay: bool,
    pub window: bool,
    pub on_top: bool,
    pub query: String,
}

/// The Minecraft-style "Controls" screen (click a key, press the new one).
#[derive(Default)]
pub struct Controls {
    pub open: bool,
    pub listening: Option<String>,
    pub query: String,
    pub note: Option<(String, bool)>,
}

#[derive(Default)]
pub struct Designer {
    pub font_open: Option<String>,
    pub font_query: String,
    pub font_mono_only: bool,
    pub font_focus: bool,
    pub previews: HashMap<String, Option<egui::TextureHandle>>,
    pub budget: u32,
}

pub enum TabKind {
    Doc(Box<Document>),
    Settings,
    Welcome,
    Tools,
}

pub struct Tab {
    pub id: u64,
    pub kind: TabKind,
}

impl Tab {
    pub fn title(&self) -> String {
        match &self.kind {
            TabKind::Doc(d) => d.title(),
            TabKind::Settings => "Settings".into(),
            TabKind::Welcome => "Welcome".into(),
            TabKind::Tools => "Tools".into(),
        }
    }
    pub fn doc(&self) -> Option<&Document> {
        if let TabKind::Doc(d) = &self.kind { Some(d) } else { None }
    }
    pub fn doc_mut(&mut self) -> Option<&mut Document> {
        if let TabKind::Doc(d) = &mut self.kind { Some(d) } else { None }
    }
    pub fn path(&self) -> Option<&Path> {
        self.doc().and_then(|d| d.path.as_deref())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SideView {
    Explorer,
    Search,
    Run,
    Designer,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Problems,
    Output,
    Terminal,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

pub enum ModalKind {
    CloseDirty(u64),
    QuitDirty,
    Delete(PathBuf),
    DeleteProject(PathBuf),
    NewClass(PathBuf),
    Info,
}

pub struct Modal {
    pub kind: ModalKind,
    pub title: String,
    pub message: String,
    pub input: Option<String>,
    pub focus: bool,
    pub choice: String,
}

/// State of the "New Project" dialog.
pub struct NewProjectDlg {
    pub name: String,
    /// index into project::TEMPLATES
    pub lang: usize,
    pub search: String,
    pub list_open: bool,
    pub focus: bool,
    /// highlighted row in the open language list
    pub hover: usize,
    pub error: Option<String>,
}

/// State of the "Edit Project" dialog.
pub struct ProjectEditDlg {
    pub root: PathBuf,
    pub name: String,
    /// index into project::TEMPLATES
    pub lang: usize,
    /// false: a plain folder without kav.json language
    pub has_lang: bool,
    pub build: String,
    pub run: String,
    pub run_builds: bool,
    /// field to focus once: 1 name, 2 build
    pub focus: u8,
    pub error: Option<String>,
}

pub enum BuildThen {
    Nothing,
    Run(Option<String>),
}

pub struct App {
    pub settings: Settings,
    pub applied_version: u64,
    pub kb: Keybindings,
    pub themes: Vec<Theme>,
    pub theme: Theme,
    pub theme_errors: Vec<String>,
    pub style_key: u64,
    /// frames left in which cached galleys must be thrown away (fonts changed)
    pub fonts_dirty: u8,
    pub atlas_fill: f32,
    pub fonts_key: String,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub next_id: u64,
    pub closed: Vec<PathBuf>,
    pub untitled_n: usize,
    pub explorer: Explorer,
    /// files copied / cut in the explorer (GUI and TUI share it): paths, cut?
    pub file_clip: Option<(Vec<PathBuf>, bool)>,
    pub search: Search,
    pub side: SideView,
    pub side_visible: bool,
    pub panel_visible: bool,
    pub panel_tab: PanelTab,
    pub panel_max: bool,
    pub terminals: Vec<Terminal>,
    pub active_term: usize,
    pub term_focus: bool,
    pub palette: Palette,
    pub palette_theme_before: Option<String>,
    pub java: JavaService,
    pub jdk_version: Option<String>,
    pub jdk_index: Option<Arc<JavaIndex>>,
    pub index_rx: Receiver<Arc<JavaIndex>>,
    pub index_tx: std::sync::mpsc::Sender<Arc<JavaIndex>>,
    pub index_job: Option<u64>,
    pub project: HashMap<PathBuf, SourceInfo>,
    pub project_classes: Vec<ClassInfo>,
    pub project_rx: Receiver<Vec<(PathBuf, SourceInfo)>>,
    pub project_tx: std::sync::mpsc::Sender<Vec<(PathBuf, SourceInfo)>>,
    pub problems: BTreeMap<PathBuf, Vec<Diag>>,
    pub output: Vec<(String, Level)>,
    pub pending_check: Option<(u64, u64, u64, PathBuf)>,
    pub pending_build: Option<(u64, BuildThen, f64)>,
    pub run_term: Option<u64>,
    /// Terminal that runs the tool installer (PATH is refreshed when it ends).
    pub tools_term: Option<u64>,
    /// the installer terminal whose output the Tools tab shows (stays after it ends)
    pub tools_log_term: Option<u64>,
    /// per tool: what the installer printed
    pub tools_live: HashMap<String, crate::tools::Live>,
    pub tools_ui: crate::tools::ToolsUi,
    pub updater: crate::update::Updater,
    /// why the last delete failed (shown by the TUI)
    pub last_error: Option<String>,
    pub toasts: Vec<(String, Level, f64)>,
    pub modal: Option<Modal>,
    pub new_project: Option<NewProjectDlg>,
    pub edit_project: Option<ProjectEditDlg>,
    /// filter of the start page's project list
    pub welcome_filter: String,
    pub recent_folders: Vec<PathBuf>,
    pub recent_files: Vec<PathBuf>,
    pub editor_focused: bool,
    pub pending_cmds: Vec<String>,
    pub editor_cmds: Vec<String>,
    pub inject: Vec<egui::Event>,
    pub settings_ui: settings_ui::State,
    pub allow_close: bool,
    pub last_poll: f64,
    pub window_focused: bool,
    pub sidebar_w: f32,
    pub panel_h: f32,
    /// terminal docked at the right instead of the bottom (drag its header to move it)
    pub panel_right: bool,
    pub panel_w: f32,
    pub status_extra: Option<String>,
    pub custom_titlebar: bool,
    pub term_counter: u64,
    pub main_choices: Vec<String>,
    pub ctx: egui::Context,
    pub selftest: Option<crate::selftest::SelfTest>,
    pub anim: f32,
    pub focus_mode: bool,
    pub cheatsheet: Cheatsheet,
    pub term_open_t: f32,
    pub editor_rect: egui::Rect,
    pub term_rect: egui::Rect,
    pub zoom_accum: f32,
    pub designer: Designer,
    pub controls: Controls,
    pub tui: crate::tui::TuiState,
    /// How often each command was used (sorts the cheatsheet).
    pub usage: HashMap<String, u32>,
}

fn now(ctx: &egui::Context) -> f64 {
    ctx.input(|i| i.time)
}

impl App {
    pub fn new(cc: &eframe::CreationContext, custom_titlebar: bool) -> App {
        let ctx = cc.egui_ctx.clone();
        egui_extras_install(&ctx);
        let mut settings = Settings::load();
        // KavIDE.exe starts the window (GUI), KavIDE-TUI.exe the terminal mode
        let mode = if crate::paths::tui_exe() { "tui" } else { "gui" };
        if settings.str("workbench.mode") != mode {
            settings.set("workbench.mode", serde_json::json!(mode));
        }
        let (themes, theme_errors) = theme::load_all();
        let (index_tx, index_rx) = channel();
        let (project_tx, project_rx) = channel();
        let theme = themes[0].clone();
        let mut app = App {
            settings,
            applied_version: 0,
            kb: Keybindings::load(),
            themes,
            theme,
            theme_errors,
            style_key: 1,
            fonts_dirty: 0,
            atlas_fill: 0.0,
            fonts_key: String::new(),
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            closed: Vec::new(),
            untitled_n: 1,
            explorer: Explorer::new(),
            file_clip: None,
            search: Search::new(),
            side: SideView::Explorer,
            side_visible: true,
            panel_visible: false,
            panel_tab: PanelTab::Terminal,
            panel_max: false,
            terminals: Vec::new(),
            active_term: 0,
            term_focus: false,
            palette: Palette::new(),
            palette_theme_before: None,
            java: JavaService::new(),
            jdk_version: None,
            jdk_index: None,
            index_rx,
            index_tx,
            index_job: None,
            project: HashMap::new(),
            project_classes: Vec::new(),
            project_rx,
            project_tx,
            problems: BTreeMap::new(),
            output: Vec::new(),
            pending_check: None,
            pending_build: None,
            last_error: None,
            run_term: None,
            tools_term: None,
            tools_log_term: None,
            tools_live: HashMap::new(),
            tools_ui: Default::default(),
            updater: Default::default(),
            toasts: Vec::new(),
            modal: None,
            new_project: None,
            edit_project: None,
            welcome_filter: String::new(),
            recent_folders: Vec::new(),
            recent_files: Vec::new(),
            editor_focused: false,
            pending_cmds: Vec::new(),
            editor_cmds: Vec::new(),
            inject: Vec::new(),
            settings_ui: settings_ui::State::default(),
            allow_close: false,
            last_poll: 0.0,
            window_focused: true,
            sidebar_w: 260.0,
            panel_h: 260.0,
            panel_right: false,
            panel_w: 520.0,
            status_extra: None,
            custom_titlebar,
            term_counter: 1,
            main_choices: Vec::new(),
            ctx: ctx.clone(),
            selftest: crate::selftest::SelfTest::from_env(),
            anim: 0.16,
            focus_mode: false,
            cheatsheet: Cheatsheet::default(),
            term_open_t: 0.0,
            editor_rect: egui::Rect::NOTHING,
            term_rect: egui::Rect::NOTHING,
            zoom_accum: 1.0,
            designer: Designer::default(),
            controls: Controls::default(),
            tui: crate::tui::TuiState::default(),
            usage: load_usage(),
        };
        ctx.options_mut(|o| {
            o.zoom_with_keyboard = false;
        });
        if let Some(e) = app.settings.error.clone() {
            app.toast(e, Level::Error);
        }
        if let Some(e) = app.kb.error.clone() {
            app.toast(e, Level::Error);
        }
        for e in app.theme_errors.clone() {
            app.log(e, Level::Warn);
        }
        app.apply_settings(&ctx);
        app.restore_session();
        // the start page with the projects comes first (restored editors stay behind it)
        if app.settings.str("workbench.startupEditor") == "welcomePage" {
            app.open_welcome();
        }
        // Java service + index
        if std::env::var("KAV_NOJAVA").is_err() { app.java.start(&app.settings.str("java.home"), ctx.clone()); }
        if java::index_file().exists() {
            java::load_index_async(app.index_tx.clone(), ctx.clone());
        }
        // KavIDE updates: clean up after the last one, look for a new one (asks first)
        crate::update::cleanup();
        if app.settings.bool("update.checkOnStartup") && (std::env::var("KAV_SELFTEST").is_err() || std::env::var("KAV_UPDATE_CHECK").is_ok()) {
            app.updater.check(&ctx, false);
        }
        app
    }

    /// Restart into the freshly installed version (unsaved files: ask to save first).
    pub fn restart_after_update(&mut self) {
        let dirty = self.tabs.iter().filter(|t| t.doc().map(|d| d.dirty).unwrap_or(false)).count();
        if dirty > 0 {
            self.toast(format!("{dirty} file(s) not saved - save them, then restart."), Level::Warn);
            return;
        }
        self.save_session();
        match crate::update::restart() {
            Ok(_) => {
                self.allow_close = true;
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.toast(format!("Could not restart: {e}"), Level::Error),
        }
    }

    // ------------------------------------------------------------ helpers

    pub fn log(&mut self, s: impl Into<String>, level: Level) {
        let s = s.into();
        for line in s.lines() {
            self.output.push((line.to_string(), level));
        }
        if self.output.len() > 5000 {
            self.output.drain(..1000);
        }
    }

    pub fn toast(&mut self, s: impl Into<String>, level: Level) {
        let s = s.into();
        self.log(s.clone(), level);
        let t = now(&self.ctx);
        self.toasts.push((s, level, t));
    }

    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn workspace(&self) -> Option<PathBuf> {
        self.explorer.root_path().map(Path::to_path_buf)
    }

    pub fn active_doc(&self) -> Option<&Document> {
        self.tabs.get(self.active).and_then(|t| t.doc())
    }

    pub fn active_doc_mut(&mut self) -> Option<&mut Document> {
        let a = self.active;
        self.tabs.get_mut(a).and_then(|t| t.doc_mut())
    }

    pub fn editor_settings(&self) -> EditorSettings {
        EditorSettings::from(&self.settings)
    }

    pub fn theme_names(&self) -> Vec<String> {
        self.themes.iter().map(|t| t.name.clone()).collect()
    }

    // ------------------------------------------------------------ settings / theme / fonts

    pub fn apply_settings(&mut self, ctx: &egui::Context) {
        let s = &self.settings;
        let name = s.str("workbench.colorTheme");
        let mut t = self.themes.iter().find(|t| t.name == name).cloned().unwrap_or_else(|| self.themes[0].clone());
        t.apply_color_customizations(&s.object("workbench.colorCustomizations"));
        t.apply_token_map(&s.object("editor.tokenColorCustomizations"));
        self.theme = t;
        let ui_font = s.int("workbench.uiFontSize") as f32;
        theme::apply_to_egui(ctx, &self.theme, ui_font);
        let off = s.float("workbench.uiFontOffset") as f32;
        fonts::warm_index_once();
        let lh = s.float("editor.lineHeight") as f32;
        let fk = format!("{}|{}|{off}|{lh}|{}", s.str("workbench.uiFontFamily"), s.str("editor.fontFamily"), s.str("tui.fontFamily"));
        if fk != self.fonts_key {
            self.fonts_key = fk;
            ctx.set_fonts(fonts::build(&s.str("workbench.uiFontFamily"), &s.str("editor.fontFamily"), off, lh, &s.str("tui.fontFamily")));
            // new fonts are only active from the next frame on - cached text layouts must be redone then
            self.fonts_dirty = 2;
        }
        icons::ICON_MODE.store(
            match s.str("workbench.iconTheme").as_str() {
                "monochrome" => 1,
                "none" => 2,
                _ => 0,
            },
            std::sync::atomic::Ordering::Relaxed,
        );
        let speed = s.float("workbench.animationSpeed") as f32;
        let anim = match s.str("workbench.animations").as_str() {
            "off" => 0.0,
            "subtle" => 0.08 * speed,
            _ => 0.16 * speed,
        };
        self.anim = anim;
        ctx.style_mut(|st| {
            st.animation_time = anim;
            st.scroll_animation = if anim > 0.0 { egui::style::ScrollAnimation::duration(anim * 1.4) } else { egui::style::ScrollAnimation::none() };
        });
        ctx.set_zoom_factor(s.float("window.zoomLevel") as f32);
        self.explorer.exclude = s.list("files.exclude");
        self.explorer.folders_first = s.bool("explorer.sortFoldersFirst");
        self.explorer.refresh();
        self.style_key = self.style_key.wrapping_add(0x9e3779b97f4a7c15).rotate_left(7) ^ s.version;
        for t in self.tabs.iter_mut() {
            if let Some(d) = t.doc_mut() {
                d.galley_cache = None;
                d.hl.key = 0;
            }
        }
        self.applied_version = s.version;
    }

    pub fn reload_themes(&mut self) {
        let (themes, errs) = theme::load_all();
        self.themes = themes;
        for e in errs {
            self.toast(e, Level::Warn);
        }
        let ctx = self.ctx.clone();
        self.apply_settings(&ctx);
    }

    // ------------------------------------------------------------ files

    pub fn open_file(&mut self, path: &Path, preview: bool) -> Option<usize> {
        let path = std::fs::canonicalize(path).map(strip_unc).unwrap_or_else(|_| path.to_path_buf());
        if let Some(i) = self.tabs.iter().position(|t| t.path() == Some(&path)) {
            if !preview {
                if let Some(d) = self.tabs[i].doc_mut() {
                    d.preview = false;
                }
            }
            self.set_active(i);
            return Some(i);
        }
        let id = self.new_id();
        match Document::open(id, &path) {
            Ok(mut d) => {
                d.preview = preview;
                d.last_edit = now(&self.ctx) - 100.0;
                let tab = Tab { id, kind: TabKind::Doc(Box::new(d)) };
                // replace an existing preview tab
                let idx = if let Some(pi) = self.tabs.iter().position(|t| t.doc().map(|d| d.preview && !d.dirty).unwrap_or(false)).filter(|_| preview) {
                    self.tabs[pi] = tab;
                    pi
                } else {
                    let at = if self.tabs.is_empty() { 0 } else { (self.active + 1).min(self.tabs.len()) };
                    self.tabs.insert(at, tab);
                    at
                };
                self.set_active(idx);
                self.recent_files.retain(|p| p != &path);
                self.recent_files.insert(0, path.clone());
                self.recent_files.truncate(20);
                self.explorer.reveal(&path);
                Some(idx)
            }
            Err(e) => {
                self.toast(e, Level::Error);
                None
            }
        }
    }

    pub fn set_active(&mut self, i: usize) {
        if i != self.active && self.settings.str("files.autoSave") == "onFocusChange" {
            self.save_all(false);
        }
        self.active = i.min(self.tabs.len().saturating_sub(1));
        if let Some(p) = self.tabs.get(self.active).and_then(|t| t.path()).map(Path::to_path_buf) {
            self.explorer.selected = Some(p);
        }
        if let Some(d) = self.active_doc_mut() {
            d.focus = true;
        }
    }

    pub fn new_untitled(&mut self) {
        let id = self.new_id();
        let n = self.untitled_n;
        self.untitled_n += 1;
        let d = Document::new_untitled(id, n);
        let at = (self.active + 1).min(self.tabs.len());
        self.tabs.insert(at, Tab { id, kind: TabKind::Doc(Box::new(d)) });
        self.set_active(at);
    }

    pub fn open_welcome(&mut self) {
        if let Some(i) = self.tabs.iter().position(|t| matches!(t.kind, TabKind::Welcome)) {
            self.active = i;
            return;
        }
        let id = self.new_id();
        self.tabs.insert(0, Tab { id, kind: TabKind::Welcome });
        self.active = 0;
    }

    pub fn open_settings_ui(&mut self) {
        if let Some(i) = self.tabs.iter().position(|t| matches!(t.kind, TabKind::Settings)) {
            self.active = i;
        } else {
            let id = self.new_id();
            let at = (self.active + 1).min(self.tabs.len());
            self.tabs.insert(at, Tab { id, kind: TabKind::Settings });
            self.active = at;
        }
        self.settings_ui.focus_search = true;
    }

    pub fn open_folder(&mut self, p: &Path) {
        let p = std::fs::canonicalize(p).map(strip_unc).unwrap_or_else(|_| p.to_path_buf());
        // close editors of the previous folder that aren't dirty
        if let Some(old) = self.workspace() {
            if old != p {
                self.tabs.retain(|t| !(t.doc().map(|d| !d.dirty && d.path.as_ref().map(|x| x.starts_with(&old)).unwrap_or(false)).unwrap_or(false)));
                self.active = 0;
            }
        }
        self.explorer.open(&p);
        self.recent_folders.retain(|x| x != &p);
        self.recent_folders.insert(0, p.clone());
        self.recent_folders.truncate(12);
        self.project.clear();
        self.project_classes.clear();
        self.problems.clear();
        java::scan_project(p.clone(), self.project_tx.clone(), self.ctx.clone());
        self.side = SideView::Explorer;
        self.side_visible = true;
        self.save_session();
    }

    pub fn close_folder(&mut self) {
        self.explorer.close();
        self.project.clear();
        self.project_classes.clear();
        self.problems.clear();
        self.save_session();
    }

    pub fn pick_folder(&mut self) {
        let mut dlg = rfd::FileDialog::new();
        // start in the Projects folder (where new projects are made)
        let projects = crate::project::projects_dir();
        if projects.is_dir() {
            dlg = dlg.set_directory(projects);
        } else if let Some(w) = self.workspace() {
            dlg = dlg.set_directory(w);
        }
        if let Some(p) = dlg.pick_folder() {
            self.open_folder(&p);
        }
    }

    pub fn pick_file(&mut self) {
        let mut dlg = rfd::FileDialog::new();
        if let Some(w) = self.workspace() {
            dlg = dlg.set_directory(w);
        }
        if let Some(files) = dlg.pick_files() {
            for f in files {
                self.open_file(&f, false);
            }
        }
    }

    /// Save the active document (Save As for untitled). Returns false if cancelled/failed.
    pub fn save_tab(&mut self, i: usize, save_as: bool) -> bool {
        let (trim, fnl, fmt) = (self.settings.bool("files.trimTrailingWhitespace"), self.settings.bool("files.insertFinalNewline"), self.settings.bool("editor.formatOnSave"));
        let unit = self.editor_settings().unit();
        let fopts = crate::format::FormatOptions::from(&self.settings);
        let ws = self.workspace();
        let Some(tab) = self.tabs.get_mut(i) else { return false };
        let Some(d) = tab.doc_mut() else { return false };
        if d.path.is_none() || save_as {
            let mut dlg = rfd::FileDialog::new().set_file_name(d.title());
            if let Some(w) = ws.as_ref() {
                dlg = dlg.set_directory(w);
            }
            match dlg.save_file() {
                Some(p) => d.set_path(p),
                None => return false,
            }
        }
        if fmt && crate::format::supported(d.lang) {
            let t = crate::format::format(&d.text, d.lang, &unit, &fopts);
            if t != d.text {
                d.text = t;
                d.rev += 1;
            }
        }
        d.preview = false;
        let path = d.path.clone().unwrap();
        let res = d.save(trim, fnl);
        let is_java = d.lang.id == "java";
        let text = d.text.clone();
        match res {
            Ok(_) => {
                self.after_save(&path, is_java, &text);
                true
            }
            Err(e) => {
                self.toast(e, Level::Error);
                false
            }
        }
    }

    fn after_save(&mut self, path: &Path, is_java: bool, text: &str) {
        let ctx = self.ctx.clone();
        if path == paths::settings_file() {
            self.settings.reload();
            if let Some(e) = self.settings.error.clone() {
                self.toast(e, Level::Error);
            }
            self.apply_settings(&ctx);
        } else if path == paths::keybindings_file() {
            self.kb.reload();
            if let Some(e) = self.kb.error.clone() {
                self.toast(e, Level::Error);
            } else {
                self.toast("Keybindings reloaded.", Level::Info);
            }
        } else if path.starts_with(paths::themes()) {
            self.reload_themes();
        }
        if is_java {
            let info = java::parse_source(text);
            self.project.insert(path.to_path_buf(), info);
            self.rebuild_project_classes();
        }
        self.explorer.refresh();
    }

    pub fn save_all(&mut self, include_untitled: bool) {
        for i in 0..self.tabs.len() {
            let dirty = self.tabs[i].doc().map(|d| d.dirty && (d.path.is_some() || include_untitled)).unwrap_or(false);
            if dirty {
                self.save_tab(i, false);
            }
        }
    }

    pub fn close_tab(&mut self, i: usize, force: bool) {
        if i >= self.tabs.len() {
            return;
        }
        if !force {
            if let Some(d) = self.tabs[i].doc() {
                if d.dirty {
                    let id = self.tabs[i].id;
                    self.modal = Some(Modal {
                        kind: ModalKind::CloseDirty(id),
                        title: "Kav IDE".into(),
                        message: format!("Do you want to save the changes you made to {}?\n\nYour changes will be lost if you don't save them.", d.title()),
                        input: None,
                        focus: true,
                        choice: String::new(),
                    });
                    return;
                }
            }
        }
        if let Some(p) = self.tabs[i].path().map(Path::to_path_buf) {
            self.closed.push(p);
        }
        self.tabs.remove(i);
        if self.active > i || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
        if let Some(d) = self.active_doc_mut() {
            d.focus = true;
        }
    }

    pub fn close_tab_id(&mut self, id: u64, force: bool) {
        if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
            self.close_tab(i, force);
        }
    }

    /// Ctrl+C / Ctrl+X on files. The paths also go to the system clipboard as text.
    pub fn clip_files(&mut self, paths: Vec<PathBuf>, cut: bool) {
        if paths.is_empty() {
            return;
        }
        let text = paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("
");
        self.ctx.copy_text(text);
        if !self.settings.str("workbench.mode").eq_ignore_ascii_case("tui") {
            let name = paths[0].file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let what = if paths.len() > 1 { format!("{} items", paths.len()) } else { format!("'{name}'") };
            self.toast(format!("{} {what}  ·  Ctrl+V pastes it", if cut { "Cut" } else { "Copied" }), Level::Info);
        }
        self.file_clip = Some((paths, cut));
    }

    /// Ctrl+V on files: copy (or move, after a cut) the clipboard files into `target`
    /// (a folder, or the folder of a file). Returns the new paths.
    pub fn paste_files(&mut self, target: &Path) -> Vec<PathBuf> {
        let Some((paths, cut)) = self.file_clip.clone() else { return Vec::new() };
        let dir = crate::fileops::paste_dir(target);
        let mut out = Vec::new();
        for src in paths {
            if !src.exists() {
                self.toast(format!("'{}' no longer exists.", src.display()), Level::Error);
                continue;
            }
            if src.is_dir() && dir.starts_with(&src) && !(cut && src.parent() == Some(dir.as_path())) {
                self.toast("A folder cannot be pasted into itself.", Level::Error);
                continue;
            }
            let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if cut {
                if src.parent() == Some(dir.as_path()) {
                    out.push(src);
                    continue;
                }
                let to = crate::fileops::unique_dest(&dir, &name, src.is_dir());
                match crate::fileops::move_path(&src, &to) {
                    Ok(_) => {
                        self.on_path_renamed(&src, &to);
                        out.push(to);
                    }
                    Err(e) => self.toast(format!("Could not move '{name}': {e}"), Level::Error),
                }
            } else {
                let to = crate::fileops::unique_dest(&dir, &name, src.is_dir());
                match crate::fileops::copy_recursive(&src, &to) {
                    Ok(_) => {
                        crate::fileops::fix_java_copy(&src, &to);
                        out.push(to);
                    }
                    Err(e) => self.toast(format!("Could not copy '{name}': {e}"), Level::Error),
                }
            }
        }
        if cut {
            // like VS Code: a cut can be pasted once
            self.file_clip = None;
        }
        self.explorer.refresh();
        if let Some(last) = out.last() {
            self.explorer.reveal(last);
        }
        out
    }

    /// Duplicate a file or folder next to itself ("notes-copy.txt", "MainCopy.java").
    pub fn duplicate_path(&mut self, src: &Path) -> Option<PathBuf> {
        let dir = src.parent()?.to_path_buf();
        let name = src.file_name()?.to_string_lossy().to_string();
        let to = crate::fileops::unique_dest(&dir, &name, src.is_dir());
        match crate::fileops::copy_recursive(src, &to) {
            Ok(_) => {
                crate::fileops::fix_java_copy(src, &to);
                self.explorer.refresh();
                self.explorer.reveal(&to);
                Some(to)
            }
            Err(e) => {
                self.toast(format!("Could not duplicate '{name}': {e}"), Level::Error);
                None
            }
        }
    }

    /// Drag & drop in the explorer: move a file / folder into another folder (Ctrl+Z undoes it).
    pub fn move_into(&mut self, src: &Path, dir: &Path) {
        let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let dest = dir.join(&name);
        if dest == src || dir.starts_with(src) {
            return;
        }
        if dest.exists() {
            self.toast(format!("'{name}' already exists in '{}'.", dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()), Level::Warn);
            return;
        }
        match crate::fileops::move_path(src, &dest) {
            Ok(_) => {
                self.explorer.undo_moves.push((src.to_path_buf(), dest.clone()));
                self.on_path_renamed(src, &dest);
                self.explorer.expanded.insert(dir.to_path_buf());
                self.explorer.refresh();
                self.explorer.reveal(&dest);
                let to = crate::paths::relative(dir, self.explorer.root_path());
                self.toast(format!("Moved '{name}' to {}  ·  Ctrl+Z undoes it", if to.is_empty() || to == "." { "the top folder".to_string() } else { to }), Level::Info);
            }
            Err(e) => self.toast(format!("Could not move '{name}': {e}"), Level::Error),
        }
    }

    /// Files dropped in from Windows onto the explorer: copy them into the folder.
    pub fn import_files(&mut self, files: &[PathBuf], dir: &Path) {
        let mut last = None;
        let mut n = 0;
        for f in files {
            let Some(name) = f.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
            if dir.starts_with(f) || f.parent() == Some(dir) {
                continue;
            }
            let dest = crate::fileops::unique_dest(dir, &name, f.is_dir());
            match crate::fileops::copy_recursive(f, &dest) {
                Ok(_) => {
                    n += 1;
                    last = Some(dest);
                }
                Err(e) => self.toast(format!("Could not copy '{name}': {e}"), Level::Error),
            }
        }
        if let Some(l) = last {
            self.explorer.expanded.insert(dir.to_path_buf());
            self.explorer.refresh();
            self.explorer.reveal(&l);
            if n == 1 && l.is_file() {
                self.open_file(&l, true);
            }
            self.toast(format!("Copied {n} item{} into {}", if n == 1 { "" } else { "s" }, dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()), Level::Info);
        }
    }

    /// Files dropped anywhere else in the window: open them (a folder opens as the workspace).
    pub fn open_dropped(&mut self, files: Vec<PathBuf>) {
        if let Some(d) = files.iter().find(|p| p.is_dir()) {
            self.open_folder(&d.clone());
            return;
        }
        let mut last = None;
        for f in files.iter().filter(|p| p.is_file()) {
            last = self.open_file(f, false).or(last);
        }
        if let Some(i) = last {
            self.set_active(i);
        }
    }

    /// Rename a file or folder. On Windows a folder can't be renamed while a shell stands
    /// inside it, so terminals started there are ended first (like when deleting).
    pub fn rename_path(&mut self, from: &Path, to: &Path) -> Result<(), String> {
        if let Some(par) = to.parent() {
            let _ = std::fs::create_dir_all(par);
        }
        let mut res = std::fs::rename(from, to);
        let mut closed = 0;
        if res.is_err() && from.is_dir() {
            closed = self.release_folder(from);
            if closed > 0 {
                res = std::fs::rename(from, to);
                if res.is_err() {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    res = std::fs::rename(from, to);
                }
            }
        }
        match res {
            Ok(_) => {
                self.on_path_renamed(from, to);
                if closed > 0 {
                    self.toast(format!("{closed} terminal(s) inside the folder were closed for the rename."), Level::Info);
                }
                Ok(())
            }
            Err(e) => {
                let hint = if e.raw_os_error() == Some(32) || e.raw_os_error() == Some(5) {
                    if self.terminals.is_empty() {
                        " - another program (Windows Explorer, a console, a running program) is using it. Close that and try again."
                    } else {
                        " - probably a terminal is inside it ('cd ..' there or close it) and try again."
                    }
                } else {
                    ""
                };
                Err(format!("Could not rename: {e}{hint}"))
            }
        }
    }

    /// A file or folder was renamed / moved: open tabs and project data follow it.
    pub fn on_path_renamed(&mut self, from: &Path, to: &Path) {
        let moved = |p: &Path| -> Option<PathBuf> {
            p.strip_prefix(from).ok().map(|rest| if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) })
        };
        // the open project itself (or a folder above it) was renamed: follow it
        if let Some(np) = self.workspace().and_then(|w| moved(&w)) {
            let expanded: Vec<PathBuf> = self.explorer.expanded.iter().map(|e| moved(e).unwrap_or_else(|| e.clone())).collect();
            let sel = self.explorer.selected.as_ref().map(|s| moved(s).unwrap_or_else(|| s.clone()));
            self.explorer.open(&np);
            self.explorer.expanded.retain(|e| !e.starts_with(from));
            self.explorer.expanded.extend(expanded);
            self.explorer.selected = sel;
            self.explorer.refresh();
        } else {
            let ex: Vec<PathBuf> = self.explorer.expanded.iter().filter_map(|e| moved(e)).collect();
            self.explorer.expanded.retain(|e| !e.starts_with(from));
            self.explorer.expanded.extend(ex);
            if let Some(s) = self.explorer.selected.as_ref().and_then(|s| moved(s)) {
                self.explorer.selected = Some(s);
            }
            self.explorer.refresh();
        }
        for r in self.recent_files.iter_mut() {
            if let Some(np) = moved(r) {
                *r = np;
            }
        }
        for r in self.recent_folders.iter_mut() {
            if let Some(np) = moved(r) {
                *r = np;
            }
        }
        for t in self.terminals.iter_mut() {
            if let Some(np) = t.cwd.as_deref().and_then(|c| moved(c)) {
                t.cwd = Some(np);
            }
        }
        let keys: Vec<PathBuf> = self.problems.keys().filter(|k| k.starts_with(from)).cloned().collect();
        for k in keys {
            if let (Some(v), Some(nk)) = (self.problems.remove(&k), moved(&k)) {
                self.problems.insert(nk, v);
            }
        }
        for t in self.tabs.iter_mut() {
            if let Some(d) = t.doc_mut() {
                if let Some(p) = d.path.clone() {
                    if let Ok(rest) = p.strip_prefix(from) {
                        let np = if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) };
                        d.set_path(np);
                    }
                }
            }
        }
        if let Some(info) = self.project.remove(from) {
            self.project.insert(to.to_path_buf(), info);
        }
        if let Some((clip, _)) = self.file_clip.as_mut() {
            for c in clip.iter_mut() {
                if let Ok(rest) = c.strip_prefix(from) {
                    *c = if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) };
                }
            }
        }
    }

    /// Terminals started inside `p` keep the folder locked on Windows: end them first.
    fn release_folder(&mut self, p: &Path) -> usize {
        let mut killed = 0;
        let mut i = 0;
        while i < self.terminals.len() {
            if self.terminals[i].cwd.as_ref().map(|c| c.starts_with(p)).unwrap_or(false) {
                let mut t = self.terminals.remove(i);
                t.kill();
                if self.run_term == Some(t.id) {
                    self.run_term = None;
                }
                killed += 1;
            } else {
                i += 1;
            }
        }
        if killed > 0 {
            self.active_term = self.active_term.min(self.terminals.len().saturating_sub(1));
            // give Windows a moment to let go of the folder
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        killed
    }

    /// Move a file / folder to the recycle bin. Returns the reason when it did not work.
    pub fn delete_path(&mut self, p: &Path) -> Option<String> {
        self.release_folder(p);
        let mut res = trash::delete(p);
        if res.is_err() && p.exists() {
            // a just-ended shell may still be shutting down: try once more
            std::thread::sleep(std::time::Duration::from_millis(400));
            res = trash::delete(p);
        }
        match res {
            Ok(_) => {
                let ids: Vec<u64> = self.tabs.iter().filter(|t| t.path().map(|x| x.starts_with(p)).unwrap_or(false)).map(|t| t.id).collect();
                for id in ids {
                    self.close_tab_id(id, true);
                }
                self.problems.retain(|k, _| !k.starts_with(p));
                self.project.retain(|k, _| !k.starts_with(p));
                self.rebuild_project_classes();
                self.explorer.refresh();
                None
            }
            Err(e) => {
                // fall back to permanent delete is NOT done automatically
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let hint = if self.terminals.is_empty() {
                    "Another program (Windows Explorer, a console, a running program) is using it - close that and try again."
                } else {
                    "Probably a terminal is still inside it - close the terminal (or 'cd ..' in it) and try again."
                };
                let msg = format!("Could not delete '{name}': {e}. {hint}");
                self.toast(msg.clone(), Level::Error);
                Some(msg)
            }
        }
    }

    pub fn reveal_in_os(&self, p: &Path) {
        #[cfg(windows)]
        {
            let mut c = std::process::Command::new("explorer.exe");
            if p.is_dir() {
                c.arg(p);
            } else {
                c.arg(format!("/select,{}", p.display()));
            }
            let _ = c.spawn();
        }
        #[cfg(not(windows))]
        {
            let _ = std::process::Command::new("xdg-open").arg(p.parent().unwrap_or(p)).spawn();
        }
    }

    fn rebuild_project_classes(&mut self) {
        self.project_classes = self.project.values().flat_map(|s| s.classes.iter().cloned()).collect();
    }

    /// Package name for a new class in `dir` (relative to the source root).
    fn package_for(&self, dir: &Path) -> String {
        if let Some(ws) = self.workspace() {
            let lay = java::layout(&ws, &self.settings);
            for r in &lay.src_roots {
                if let Ok(rel) = dir.strip_prefix(r) {
                    return rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join(".");
                }
            }
        }
        String::new()
    }

    pub fn create_java_class(&mut self, dir: &Path, name: &str) {
        let name = name.trim().trim_end_matches(".java");
        if name.is_empty() || !name.chars().next().unwrap().is_alphabetic() {
            self.toast("Invalid class name.", Level::Error);
            return;
        }
        let (kind, name) = match name.split_once(' ') {
            Some((k, n)) if ["interface", "enum", "record", "class"].contains(&k) => (k, n.trim()),
            _ => ("class", name),
        };
        let pkg = self.package_for(dir);
        let path = dir.join(format!("{name}.java"));
        if path.exists() {
            self.toast(format!("{} already exists.", path.display()), Level::Error);
            return;
        }
        let mut src = String::new();
        if !pkg.is_empty() {
            src.push_str(&format!("package {pkg};\n\n"));
        }
        let body = if kind == "record" { format!("public record {name}() {{\n}}\n") } else { format!("public {kind} {name} {{\n\n}}\n") };
        src.push_str(&body);
        if let Err(e) = std::fs::write(&path, src) {
            self.toast(format!("Could not create class: {e}"), Level::Error);
            return;
        }
        self.explorer.refresh();
        if let Some(i) = self.open_file(&path, false) {
            if let Some(d) = self.tabs[i].doc_mut() {
                let line = if pkg.is_empty() { 1 } else { 3 };
                d.goto_line(line, 4);
            }
        }
    }

    // ------------------------------------------------------------ projects (all languages)

    /// The KavIDE project file of the open folder (None for plain folders).
    pub fn project_config(&self) -> Option<(PathBuf, crate::project::Config)> {
        let ws = self.workspace()?;
        let c = crate::project::Config::load(&ws)?;
        Some((ws, c))
    }

    /// Open the "New Project" dialog (GUI) or popup (TUI).
    pub fn ask_new_project(&mut self, lang: &str) {
        let idx = crate::project::TEMPLATES.iter().position(|t| t.id == lang).unwrap_or(0);
        self.new_project = Some(NewProjectDlg { name: String::new(), lang: idx, search: String::new(), list_open: false, focus: true, hover: idx, error: None });
    }

    /// Create Projects/<name> for a language and open it.
    pub fn create_project(&mut self, name: &str, lang: &str) -> Result<PathBuf, String> {
        let (root, main) = crate::project::create(name, lang)?;
        self.open_folder(&root);
        self.explorer.expanded.insert(root.join("src"));
        self.explorer.refresh();
        if let Some(i) = self.open_file(&main, false) {
            self.set_active(i);
        }
        let t = crate::project::template(lang);
        match t.and_then(crate::project::missing_tool) {
            Some(m) => self.toast(format!("Project '{}' created. Note: {m}", name.trim()), Level::Warn),
            None => self.toast(format!("Project '{}' created in Projects. F5 runs it.", name.trim()), Level::Info),
        }
        Ok(root)
    }

    /// Open a project: the folder, its src expanded and the start file.
    pub fn open_project(&mut self, root: &Path) {
        self.open_folder(root);
        self.explorer.expanded.insert(root.join("src"));
        self.explorer.refresh();
        if let Some(t) = crate::project::Config::load(root).and_then(|c| c.template()) {
            let main = root.join(t.main);
            if main.is_file() {
                if let Some(i) = self.open_file(&main, false) {
                    self.set_active(i);
                }
            }
        }
    }

    /// Open the "Edit Project" dialog (name, language, build / run commands).
    pub fn ask_edit_project(&mut self, root: &Path, rename: bool) {
        let c = crate::project::Config::load(root).unwrap_or_default();
        let name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let lang = crate::project::TEMPLATES.iter().position(|t| t.id == c.language).unwrap_or(0);
        self.edit_project = Some(ProjectEditDlg {
            root: root.to_path_buf(),
            name,
            lang,
            has_lang: !c.language.is_empty(),
            build: c.build,
            run: c.run,
            run_builds: c.run_builds,
            focus: if rename { 1 } else { 2 },
            error: None,
        });
    }

    /// Save the edit dialog: rename the folder if the name changed, write kav.json.
    pub fn apply_project_edit(&mut self, d: &ProjectEditDlg) -> Result<PathBuf, String> {
        let old_cfg = crate::project::Config::load(&d.root);
        let t = &crate::project::TEMPLATES[d.lang];
        let lang_changed = d.has_lang && old_cfg.as_ref().map(|c| c.language != t.id).unwrap_or(true);
        let to = crate::project::rename(&d.root, &d.name)?;
        if to != d.root {
            let open = self.workspace().map(|w| w.starts_with(&d.root)).unwrap_or(false);
            self.on_path_renamed(&d.root, &to);
            for r in self.recent_folders.iter_mut() {
                if r == &d.root {
                    *r = to.clone();
                }
            }
            if open {
                self.open_folder(&to);
            }
        }
        if old_cfg.is_some() || d.has_lang {
            let mut c = crate::project::Config::load(&to).unwrap_or_default();
            c.name = d.name.trim().to_string();
            if d.has_lang {
                c.language = t.id.to_string();
            }
            // a new language without own commands: take the template's
            let (build, run) = if lang_changed && d.build == old_cfg.as_ref().map(|c| c.build.clone()).unwrap_or_default() && d.run == old_cfg.as_ref().map(|c| c.run.clone()).unwrap_or_default() {
                (t.build.to_string(), t.run.to_string())
            } else {
                (d.build.clone(), d.run.clone())
            };
            c.build = build;
            c.run = run;
            c.run_builds = d.run_builds;
            crate::project::save_config(&to, &c)?;
        }
        self.explorer.refresh();
        Ok(to)
    }

    /// Ask before moving a project to the recycle bin (GUI).
    pub fn ask_delete_project(&mut self, root: &Path) {
        let name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.modal = Some(Modal {
            kind: ModalKind::DeleteProject(root.to_path_buf()),
            title: format!("Delete the project '{name}'?"),
            message: "The whole folder with all files goes to the recycle bin (you can restore it from there).".into(),
            input: None,
            focus: true,
            choice: String::new(),
        });
    }

    /// Move a project to the recycle bin; closes it first when it is open.
    pub fn delete_project(&mut self, root: &Path) -> bool {
        if self.workspace().map(|w| w.starts_with(root)).unwrap_or(false) {
            let ids: Vec<u64> = self.tabs.iter().filter(|t| t.path().map(|x| x.starts_with(root)).unwrap_or(false)).map(|t| t.id).collect();
            for id in ids {
                self.close_tab_id(id, true);
            }
            self.close_folder();
        }
        if let Some(e) = self.delete_path(root) {
            self.last_error = Some(e);
            return false;
        }
        self.recent_folders.retain(|r| r != root);
        self.save_session();
        let name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.toast(format!("Project '{name}' moved to the recycle bin."), Level::Info);
        true
    }

    /// Quick pick of the projects in the Projects folder.
    pub fn pick_project(&mut self) {
        let mut items = Vec::new();
        for (p, lang) in crate::project::list_projects() {
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let mut it = PItem::new(format!("project|{}", p.display()), name);
            it.detail = crate::project::template(&lang).map(|t| t.name.to_string()).unwrap_or_else(|| "folder".into());
            it.icon = icons::FOLDER.into();
            items.push(it);
        }
        let mut new = PItem::new("project-new".to_string(), "New Project...".to_string());
        new.icon = icons::NEW_FOLDER.into();
        new.detail = "create one in the Projects folder".into();
        items.insert(0, new);
        let mut other = PItem::new("project-browse".to_string(), "Open Other Folder...".to_string());
        other.icon = icons::FOLDER_OPENED.into();
        items.push(other);
        self.palette.show_mode(Mode::Pick(3), items, "Open a project from the Projects folder", "");
    }

    /// Build (and maybe run) a non-Java project with the commands from kav.json.
    /// Returns false when the open folder is no such project.
    pub fn build_project(&mut self, run: bool) -> bool {
        let Some((root, cfg)) = self.project_config() else { return false };
        if cfg.language == "java" || cfg.language.is_empty() {
            return false;
        }
        if self.settings.bool("run.saveBeforeRun") {
            self.save_all(false);
        }
        if let Some(m) = cfg.template().and_then(crate::project::missing_tool) {
            self.toast(m, Level::Error);
            return true;
        }
        let build = crate::project::expand(&cfg.build, &root, &cfg);
        let run_line = crate::project::expand(&cfg.run, &root, &cfg);
        let line = match (run, build.trim().is_empty(), cfg.run_builds) {
            (false, true, _) => {
                self.toast("This project has nothing to build. F5 runs it.", Level::Info);
                return true;
            }
            (false, false, _) => build,
            (true, true, _) | (true, false, true) => run_line,
            (true, false, false) => format!("{build} && {run_line}"),
        };
        let _ = std::fs::create_dir_all(root.join("build"));
        let title = if run { format!("Run: {}", cfg.name) } else { format!("Build: {}", cfg.name) };
        self.log(format!("{} {}", if run { "Running" } else { "Building" }, line), Level::Info);
        let (prog, args) = if cfg!(windows) { ("cmd.exe".to_string(), vec!["/C".to_string(), line]) } else { ("sh".to_string(), vec!["-c".to_string(), line]) };
        self.start_run(prog, args, Some(root), title);
        true
    }

    // ------------------------------------------------------------ terminal

    pub fn new_terminal(&mut self, cwd: Option<PathBuf>) {
        let shell = self.settings.str("terminal.integrated.shell");
        let args = self.settings.str("terminal.integrated.shellArgs");
        let env = if self.settings.bool("terminal.integrated.addJdkToPath") { terminal::jdk_env(&self.settings.str("java.home")) } else { Vec::new() };
        let cwd = cwd.or_else(|| self.workspace()).or_else(|| std::env::var("USERPROFILE").ok().map(PathBuf::from));
        let mut sp = terminal::default_shell_spawn(&shell, &args, cwd.as_deref(), env.clone());
        if crate::prompt::is_kavsh(&shell) {
            // KavIDE's own bash-like shell (busybox) with the kavsh prompt
            match crate::prompt::kavsh_spawn() {
                Some((program, a, mut e)) => {
                    e.extend(env);
                    sp = terminal::Spawn { program, args: a, cwd: cwd.clone(), env: e, title: "kavsh".into(), icon: icons::TERMINAL };
                }
                None => sp = terminal::default_shell_spawn("powershell.exe", "-NoLogo", cwd.as_deref(), env),
            }
        }
        self.spawn_terminal(sp);
    }

    pub fn spawn_terminal(&mut self, mut sp: terminal::Spawn) -> Option<u64> {
        // for `neofetch`: which shell, which KavIDE mode
        sp.env.push(("KAV_SHELL".into(), sp.title.clone()));
        sp.env.push(("KAV_MODE".into(), if self.tui_active() { "tui".into() } else { "gui".into() }));
        let id = self.term_counter;
        self.term_counter += 1;
        let sb = self.settings.int("terminal.integrated.scrollback") as usize;
        match Terminal::spawn(id, sp, sb, &self.ctx) {
            Ok(t) => {
                self.terminals.push(t);
                self.active_term = self.terminals.len() - 1;
                self.panel_visible = true;
                self.panel_tab = PanelTab::Terminal;
                self.term_focus = true;
                Some(id)
            }
            Err(e) => {
                self.toast(e, Level::Error);
                None
            }
        }
    }

    pub fn open_tools(&mut self) {
        self.tools_ui.refresh();
        if let Some(i) = self.tabs.iter().position(|t| matches!(t.kind, TabKind::Tools)) {
            self.active = i;
        } else {
            let id = self.new_id();
            let at = (self.active + 1).min(self.tabs.len());
            self.tabs.insert(at, Tab { id, kind: TabKind::Tools });
            self.active = at;
        }
    }

    /// Start the installer from the Tools tab: its output shows in the tab, the terminal panel stays as it was.
    pub fn install_from_tab(&mut self, names: Vec<String>, force: bool) {
        let (vis, focus, tab) = (self.panel_visible, self.term_focus, self.active_term);
        self.install_tools_ex(&names, force);
        if self.tools_running() {
            self.tools_ui.selected.clear();
        }
        self.panel_visible = vis;
        self.term_focus = focus;
        if vis {
            self.active_term = tab.min(self.terminals.len().saturating_sub(1));
        }
    }

    /// Delete a portable tool (after the user said yes). The JDK: stop the Java service first.
    pub fn uninstall_tool(&mut self, id: &'static str) {
        let Some(t) = crate::tools::def(id) else { return };
        let crate::tools::Found::Portable(dir) = crate::tools::find(t, &self.settings.str("java.home")) else {
            self.toast(format!("{} is not in KavIDE's folder - nothing to remove.", t.name), Level::Warn);
            return;
        };
        if self.tools_running() {
            self.toast("Wait until the installer is done.".to_string(), Level::Warn);
            return;
        }
        if id == "jdk" {
            self.java.stop();
            self.jdk_version = None;
        }
        self.tools_ui.start_remove(id, dir, &self.ctx);
    }

    pub fn tools_running(&self) -> bool {
        self.tools_term.is_some()
    }

    /// Last lines the installer printed (for the Tools tab).
    pub fn tools_log(&self, n: usize) -> Vec<String> {
        let Some(t) = self.tools_log_term.and_then(|id| self.terminals.iter().find(|t| t.id == id)) else { return Vec::new() };
        let text = t.screen_text();
        let lines: Vec<String> = text.lines().map(|l| l.trim_end().to_string()).collect();
        let end = lines.iter().rposition(|l| !l.is_empty()).map(|i| i + 1).unwrap_or(0);
        lines[end.saturating_sub(n)..end].to_vec()
    }

    pub fn install_tools(&mut self, names: &[String]) {
        self.install_tools_ex(names, false);
    }

    /// Download the JDK and the language toolchains into the KavIDE folder (jdk/, tools/).
    /// Plain PowerShell, so it works on locked-down PCs without admin rights, Python or 7-Zip.
    /// `names`: none = all missing; `force` reinstalls.
    pub fn install_tools_ex(&mut self, names: &[String], force: bool) {
        if self.tools_running() {
            self.toast("The tool installer is already running.".to_string(), Level::Warn);
            return;
        }
        let script = match crate::tools::write_script() {
            Ok(p) => p,
            Err(e) => {
                self.toast(e, Level::Error);
                return;
            }
        };
        let home = crate::paths::home().to_path_buf();
        let mut args: Vec<String> = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"].iter().map(|s| s.to_string()).collect();
        args.push(script.display().to_string());
        args.push("-Root".into());
        args.push(home.display().to_string());
        if force {
            args.push("-Force".into());
        }
        args.extend(names.iter().cloned());
        for n in names {
            self.tools_live.remove(n);
        }
        if names.is_empty() {
            self.tools_live.clear();
        }
        let sp = terminal::Spawn { program: "powershell.exe".into(), args, cwd: Some(home), env: Vec::new(), title: "Install tools".into(), icon: icons::TERMINAL };
        self.tools_term = self.spawn_terminal(sp);
        self.tools_log_term = self.tools_term;
        if let Some(id) = self.tools_term {
            if let Some(t) = self.terminals.iter_mut().find(|t| t.id == id) {
                t.keep_open_message = true;
            }
        }
    }

    pub fn toggle_terminal(&mut self) {
        if self.panel_visible && self.panel_tab == PanelTab::Terminal {
            if self.term_focus {
                self.panel_visible = false;
                self.term_focus = false;
                if let Some(d) = self.active_doc_mut() {
                    d.focus = true;
                }
            } else {
                self.term_focus = true;
            }
        } else {
            self.panel_visible = true;
            self.panel_tab = PanelTab::Terminal;
            if self.terminals.is_empty() {
                self.new_terminal(None);
            }
            self.term_focus = true;
        }
    }

    // ------------------------------------------------------------ java: build/run/diagnostics

    fn java_layout_for(&self, file: Option<&Path>) -> Option<java::Layout> {
        match (self.workspace(), file) {
            (Some(ws), Some(f)) if f.starts_with(&ws) => Some(java::layout(&ws, &self.settings)),
            (Some(ws), None) => Some(java::layout(&ws, &self.settings)),
            (_, Some(f)) => Some(java::single_layout(f)),
            _ => None,
        }
    }

    pub fn build(&mut self, then: BuildThen) {
        if self.settings.bool("run.saveBeforeRun") {
            self.save_all(false);
        }
        let Some(ws) = self.workspace() else {
            if let BuildThen::Run(_) = then {
                self.run_single_java();
            } else {
                self.toast("Open a folder to build a Java project.", Level::Warn);
            }
            return;
        };
        if !self.java.running() {
            self.java.start(&self.settings.str("java.home"), self.ctx.clone());
        }
        let lay = java::layout(&ws, &self.settings);
        let args = self.settings.str("java.compilerArgs");
        self.log(format!("Building {} ...", ws.display()), Level::Info);
        match self.java.build(&lay.src_roots, &lay.classpath, &lay.out, &args) {
            Some(id) => {
                self.status_extra = Some(format!("{} Building...", icons::SYNC));
                self.pending_build = Some((id, then, now(&self.ctx)));
            }
            None => self.toast("The Java service is not running (is the JDK present in the jdk folder?).", Level::Error),
        }
    }

    fn run_single_java(&mut self) {
        let Some(d) = self.active_doc() else { return };
        let Some(path) = d.path.clone() else {
            self.toast("Save the file first.", Level::Warn);
            return;
        };
        let java = paths::jdk_tool(&self.settings.str("java.home"), "java");
        let mut args: Vec<String> = terminal::split_args(&self.settings.str("run.vmArgs"));
        args.push("-Dfile.encoding=UTF-8".into());
        args.push("-Dstdout.encoding=UTF-8".into());
        args.push(path.display().to_string());
        args.extend(terminal::split_args(&self.settings.str("run.programArgs")));
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        self.start_run(java.display().to_string(), args, path.parent().map(Path::to_path_buf), format!("Run: {name}"));
    }

    /// The shell the user works in (first live, non-run terminal); spawned if missing.
    fn user_shell(&mut self, cwd: Option<PathBuf>) -> Option<usize> {
        if let Some(i) = self.terminals.iter_mut().position(|t| !t.title.starts_with("Run:") && t.is_alive()) {
            return Some(i);
        }
        self.new_terminal(cwd);
        self.terminals.iter().position(|t| !t.title.starts_with("Run:"))
    }

    /// Build a command line in the syntax of the shell that really runs in the terminal
    /// (`shell` = its title: kavsh, powershell, cmd, bash ...; kavsh falls back to PowerShell
    /// when the tools are not installed yet).
    fn shell_line(&self, shell: &str, program: &str, args: &[String], cwd: Option<&Path>) -> String {
        let shell = shell.to_lowercase();
        let kavsh = crate::prompt::is_kavsh(&shell);
        let ps = shell.contains("powershell") || shell.contains("pwsh");
        let cmd = shell.contains("cmd");
        let q = |s: &str| -> String {
            if ps {
                format!("'{}'", s.replace('\'', "''"))
            } else if cmd {
                if s.contains(' ') || s.contains('&') { format!("\"{s}\"") } else { s.to_string() }
            } else {
                format!("'{}'", s.replace('\'', "'\"'\"'"))
            }
        };
        // command lines come as `cmd.exe /C <line>`: cmd types them as-is; other shells
        // (PowerShell 5 has no `&&`, quoted programs are strings there) run them from a script
        let cmd_line = program.ends_with("cmd.exe") && args.first().map(|a| a == "/C").unwrap_or(false);
        let fwd = |s: &str| if kavsh { s.replace('\\', "/") } else { s.to_string() };
        let body = if cmd_line && kavsh && !args.get(1).map(|l| l.contains("start ") || l.contains('%')).unwrap_or(false) {
            // kavsh understands the project commands directly, with Linux-style slashes
            fwd(args.get(1).map(String::as_str).unwrap_or(""))
        } else if cmd_line && !cmd {
            let line = args.get(1).cloned().unwrap_or_default();
            let script = paths::data().join("tmp").join("kav-run.cmd");
            let _ = std::fs::create_dir_all(script.parent().unwrap());
            let dir = cwd.map(|d| format!("cd /d \"{}\"\r\n", d.display())).unwrap_or_default();
            let _ = std::fs::write(&script, format!("@echo off\r\n{dir}{line}\r\n"));
            let sp = script.display().to_string();
            if ps {
                format!("& {}", q(&sp))
            } else if kavsh {
                format!("cmd.exe /C {}", q(&fwd(&sp)))
            } else {
                format!("cmd.exe //C {}", q(&sp))
            }
        } else if cmd_line || (program == "sh" && args.first().map(|a| a == "-c").unwrap_or(false)) {
            args.get(1).cloned().unwrap_or_default()
        } else {
            let mut l = if ps { format!("& {}", q(program)) } else { q(&fwd(program)) };
            for a in args {
                l.push(' ');
                l.push_str(&q(a));
            }
            l
        };
        match cwd {
            Some(d) if ps => format!("cd {}; {body}", q(&d.display().to_string())),
            Some(d) if cmd => format!("cd /d {} && {body}", q(&d.display().to_string())),
            Some(d) => format!("cd {} && {body}", q(&fwd(&d.display().to_string()))),
            None => body,
        }
    }

    fn start_run(&mut self, program: String, args: Vec<String>, cwd: Option<PathBuf>, title: String) {
        if self.settings.bool("terminal.integrated.runInShell") {
            if let Some(i) = self.user_shell(cwd.clone()) {
                let sh = self.terminals[i].title.to_lowercase();
                let line = self.shell_line(&sh, &program, &args, cwd.as_deref());
                let kavsh_line = crate::prompt::is_kavsh(&sh) || sh.contains("bash") || sh == "sh";
                self.active_term = i;
                self.panel_visible = true;
                self.term_focus = true;
                let t = &mut self.terminals[i];
                // clear a half-typed line: ESC in PSReadLine, Ctrl+E Ctrl+U in bash-like shells
                if kavsh_line {
                    t.write(&[5, 21]);
                } else {
                    t.write(&[27]);
                }
                t.write(format!("{line}\r").as_bytes());
                self.run_term = Some(t.id);
            }
            let _ = title;
            return;
        }
        // reuse/kill the previous run terminal
        if let Some(id) = self.run_term {
            if let Some(i) = self.terminals.iter().position(|t| t.id == id) {
                self.terminals[i].kill();
                self.terminals.remove(i);
            }
        }
        let env = terminal::jdk_env(&self.settings.str("java.home"));
        let sp = terminal::Spawn { program, args, cwd, env, title, icon: icons::PLAY };
        self.run_term = self.spawn_terminal(sp);
        if let Some(id) = self.run_term {
            if let Some(t) = self.terminals.iter_mut().find(|t| t.id == id) {
                t.keep_open_message = true;
            }
        }
    }

    fn run_main(&mut self, main: &str) {
        let Some(ws) = self.workspace() else { return };
        let lay = java::layout(&ws, &self.settings);
        let java = paths::jdk_tool(&self.settings.str("java.home"), "java");
        let mut args: Vec<String> = terminal::split_args(&self.settings.str("run.vmArgs"));
        args.push("-Dfile.encoding=UTF-8".into());
        args.push("-Dstdout.encoding=UTF-8".into());
        args.push("-cp".into());
        args.push(java::join_paths(&lay.classpath));
        args.push(main.to_string());
        args.extend(terminal::split_args(&self.settings.str("run.programArgs")));
        let short = main.rsplit('.').next().unwrap_or(main).to_string();
        self.start_run(java.display().to_string(), args, Some(ws), format!("Run: {short}"));
    }

    /// Find main classes: active file first, then all project files.
    fn main_classes(&self) -> Vec<String> {
        let mut v = Vec::new();
        if let Some(d) = self.active_doc() {
            if d.lang.id == "java" {
                if let Some(m) = java::parse_source(&d.text).has_main {
                    v.push(m);
                }
            }
        }
        let mut others: Vec<String> = self.project.values().filter_map(|s| s.has_main.clone()).collect();
        others.sort();
        for o in others {
            if !v.contains(&o) {
                v.push(o);
            }
        }
        v
    }

    pub fn run(&mut self) {
        // a KavIDE project of another language: its own build + run commands
        let in_project = match (self.workspace(), self.active_doc().and_then(|d| d.path.clone())) {
            (Some(ws), Some(p)) => p.starts_with(&ws),
            _ => true,
        };
        if in_project && self.build_project(true) {
            return;
        }
        let lang = self.active_doc().map(|d| d.lang.id).unwrap_or("");
        let in_ws = match (self.workspace(), self.active_doc().and_then(|d| d.path.clone())) {
            (Some(ws), Some(p)) => p.starts_with(&ws),
            (Some(_), None) => true,
            _ => false,
        };
        if lang == "java" || (lang.is_empty() && self.workspace().is_some()) || (in_ws && !self.main_classes().is_empty() && lang != "python" && lang != "javascript") && lang == "java" {
            if in_ws {
                self.build(BuildThen::Run(None));
            } else {
                if self.settings.bool("run.saveBeforeRun") {
                    let a = self.active;
                    if self.tabs.get(a).and_then(|t| t.doc()).map(|d| d.dirty).unwrap_or(false) {
                        self.save_tab(a, false);
                    }
                }
                self.run_single_java();
            }
        } else if self.active_doc().is_some() {
            self.run_file();
        } else if self.workspace().is_some() {
            self.build(BuildThen::Run(None));
        }
    }

    pub fn run_file(&mut self) {
        let a = self.active;
        if self.tabs.get(a).and_then(|t| t.doc()).map(|d| d.dirty || d.path.is_none()).unwrap_or(false) {
            if !self.save_tab(a, false) {
                return;
            }
        }
        let Some(d) = self.active_doc() else { return };
        let Some(path) = d.path.clone() else { return };
        let lang = d.lang.id;
        if lang == "java" {
            return self.run();
        }
        let map = self.settings.object("run.executorMap");
        let Some(cmd) = map.get(lang).and_then(Value::as_str) else {
            self.toast(format!("No run command configured for '{}'. Add one to \"run.executorMap\" in settings.json.", d.lang.name), Level::Warn);
            return;
        };
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let ws = self.workspace().unwrap_or(dir.clone());
        let line = cmd
            .replace("$file", &path.display().to_string())
            .replace("$dir", &dir.display().to_string())
            .replace("$name", &name)
            .replace("$workspace", &ws.display().to_string());
        let (prog, args) = if cfg!(windows) { ("cmd.exe".to_string(), vec!["/C".to_string(), line.clone()]) } else { ("sh".to_string(), vec!["-c".to_string(), line.clone()]) };
        self.start_run(prog, args, Some(dir), format!("Run: {name}"));
    }

    pub fn stop_run(&mut self) {
        if let Some(id) = self.run_term {
            if let Some(t) = self.terminals.iter_mut().find(|t| t.id == id) {
                if t.title.starts_with("Run:") {
                    t.kill();
                } else {
                    // program runs inside the user's shell: Ctrl+C
                    t.write(&[3]);
                }
            }
        }
    }

    /// Problems as a quick pick (replaces the old Problems panel).
    pub fn show_problems(&mut self) {
        let root = self.workspace();
        let mut items = Vec::new();
        for (p, ds) in &self.problems {
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            for (i, d) in ds.iter().enumerate() {
                let mut it = PItem::new(format!("{}|{}|{}", d.line, d.col, p.display()), d.message.lines().next().unwrap_or("").to_string());
                it.detail = format!("{name}:{}:{}  {}", d.line, d.col, p.parent().map(|x| paths::relative(x, root.as_deref())).unwrap_or_default());
                let err = d.severity == Severity::Error;
                it.icon = if err { icons::ERROR } else { icons::WARNING }.into();
                it.icon_color = Some(if err { self.theme.c("editorError.foreground") } else { self.theme.c("editorWarning.foreground") });
                if i == 0 {
                    it.separator = Some(name.clone());
                }
                items.push(it);
            }
        }
        let n = items.len();
        let ph = if n == 0 { "No problems have been detected.".to_string() } else { format!("{n} problem(s) - Enter jumps to the location") };
        self.palette.show_mode(Mode::Pick(1), items, &ph, "");
    }

    /// Output log as a quick pick (newest first).
    pub fn show_output(&mut self) {
        let items = self
            .output
            .iter()
            .rev()
            .take(400)
            .enumerate()
            .map(|(i, (l, lv))| {
                let mut it = PItem::new(i.to_string(), l.clone());
                let (ic, c) = match lv {
                    Level::Info => (icons::INFO, self.theme.c("editorInfo.foreground")),
                    Level::Warn => (icons::WARNING, self.theme.c("editorWarning.foreground")),
                    Level::Error => (icons::ERROR, self.theme.c("editorError.foreground")),
                };
                it.icon = ic.into();
                it.icon_color = Some(c);
                it
            })
            .collect();
        self.palette.show_mode(Mode::Pick(2), items, "Output log (newest first)", "");
    }

    fn handle_build_result(&mut self, ok: bool, diags: Vec<Diag>, then: BuildThen, started: f64) {
        self.status_extra = None;
        // replace problems with the build result
        self.problems.clear();
        let mut errors = 0;
        for dg in diags {
            if dg.severity == Severity::Error {
                errors += 1;
            }
            let key = if dg.file.as_os_str().is_empty() { PathBuf::from("(build)") } else { std::fs::canonicalize(&dg.file).map(strip_unc).unwrap_or(dg.file.clone()) };
            self.problems.entry(key).or_default().push(dg);
        }
        let secs = now(&self.ctx) - started;
        if ok {
            self.log(format!("Build finished successfully in {secs:.1}s."), Level::Info);
        } else {
            self.log(format!("Build failed with {errors} error(s)."), Level::Error);
        }
        // update open editors with build diagnostics
        for t in self.tabs.iter_mut() {
            if let Some(d) = t.doc_mut() {
                if let Some(p) = &d.path {
                    if let Some(ds) = self.problems.get(p) {
                        d.diags = ds.clone();
                    } else if d.lang.id == "java" {
                        d.diags.clear();
                    }
                }
            }
        }
        if !ok {
            self.toast(format!("Build failed with {errors} error(s)."), Level::Error);
            self.show_problems();
            return;
        }
        if let BuildThen::Run(main) = then {
            let main = match main {
                Some(m) => Some(m),
                None => {
                    let mains = self.main_classes();
                    if mains.len() > 1 && !self.active_doc().and_then(|d| java::parse_source(&d.text).has_main).is_some() {
                        self.main_choices = mains.clone();
                        let items = mains.iter().map(|m| {
                            let mut it = PItem::new(m.clone(), m.rsplit('.').next().unwrap_or(m).to_string());
                            it.detail = m.clone();
                            it.icon = icons::SYMBOL_CLASS.into();
                            it
                        }).collect();
                        self.palette.show_mode(Mode::MainClass, items, "Select the main class to run", "");
                        return;
                    }
                    mains.into_iter().next()
                }
            };
            match main {
                Some(m) => self.run_main(&m),
                None => self.toast("No class with a main method found.", Level::Warn),
            }
        }
    }

    /// Background work: Java service events, index, project scan, live checks, file changes.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let t = now(ctx);
        while let Ok(ev) = self.java.rx.try_recv() {
            match ev {
                ServiceEvent::Ready(v) => {
                    self.log(format!("Java service ready (JDK {v})."), Level::Info);
                    self.jdk_version = Some(v);
                    if self.settings.bool("java.completion.jdkIndex") && !java::index_file().exists() && self.index_job.is_none() {
                        self.index_job = self.java.index(&java::index_file());
                        self.log("Indexing the JDK for code completion...", Level::Info);
                    }
                }
                ServiceEvent::Done(id) => {
                    if Some(id) == self.index_job {
                        self.index_job = None;
                        self.log("JDK index created.", Level::Info);
                        java::load_index_async(self.index_tx.clone(), ctx.clone());
                    }
                }
                ServiceEvent::Diags { id, ok, diags } => {
                    if let Some((bid, _, _)) = &self.pending_build {
                        if *bid == id {
                            let (_, then, started) = self.pending_build.take().unwrap();
                            self.handle_build_result(ok, diags, then, started);
                            continue;
                        }
                    }
                    if let Some((cid, doc_id, rev, path)) = self.pending_check.take() {
                        if cid == id {
                            self.java.busy_check = None;
                            let mine: Vec<Diag> = diags.into_iter().filter(|d| d.file.as_os_str().is_empty() || same_file(&d.file, &path)).collect();
                            if mine.is_empty() {
                                self.problems.remove(&path);
                            } else {
                                self.problems.insert(path.clone(), mine.clone());
                            }
                            if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == doc_id) {
                                if let Some(d) = tab.doc_mut() {
                                    if d.rev == rev {
                                        d.diags = mine;
                                    } else {
                                        // text changed meanwhile: keep old marks only if still valid
                                        d.diags = mine.into_iter().filter(|x| (x.end as usize) < d.text.len()).collect();
                                    }
                                }
                            }
                        } else {
                            self.pending_check = Some((cid, doc_id, rev, path));
                        }
                    }
                }
                ServiceEvent::Failed(e) => {
                    self.log(e.clone(), Level::Error);
                    if e.starts_with("No JDK found") {
                        self.toast("No Java found. Install it without admin rights: Alt+P \u{2192} \"Tools: Install Java & Language Tools\".".to_string(), Level::Warn);
                    }
                    if self.jdk_version.is_some() || !e.contains("stopped") {
                        self.status_extra = None;
                    }
                    self.pending_check = None;
                    self.java.busy_check = None;
                    if let Some((_, _, _)) = self.pending_build.take() {
                        self.toast("Build failed: Java service stopped.", Level::Error);
                    }
                }
            }
        }
        while let Ok(idx) = self.index_rx.try_recv() {
            self.log(format!("JDK index loaded ({} classes).", idx.classes.len()), Level::Info);
            self.jdk_index = Some(idx);
        }
        while let Ok(v) = self.project_rx.try_recv() {
            for (p, s) in v {
                self.project.insert(p, s);
            }
            self.rebuild_project_classes();
        }

        // live diagnostics for the active Java document
        if self.settings.bool("java.diagnostics.enabled") && self.pending_check.is_none() && self.java.running() && self.jdk_version.is_some() {
            let delay = self.settings.int("java.diagnostics.delay") as f64 / 1000.0;
            let a = self.active;
            let lay_input = self.tabs.get(a).and_then(|t| t.doc()).filter(|d| d.lang.id == "java" && d.path.is_some() && d.rev != d.check_rev && t - d.last_edit >= delay).map(|d| (d.id, d.rev, d.path.clone().unwrap(), d.text.clone()));
            if let Some((doc_id, rev, path, text)) = lay_input {
                if let Some(lay) = self.java_layout_for(Some(&path)) {
                    if let Some(id) = self.java.check(&path, &text, &lay.src_roots, &lay.classpath) {
                        self.pending_check = Some((id, doc_id, rev, path));
                    }
                }
                if let Some(d) = self.tabs.get_mut(a).and_then(|t| t.doc_mut()) {
                    d.check_rev = rev;
                }
            } else if let Some(d) = self.tabs.get(a).and_then(|t| t.doc()) {
                if d.lang.id == "java" && d.rev != d.check_rev {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
            }
        }

        // auto save
        if self.settings.str("files.autoSave") == "afterDelay" {
            let delay = self.settings.int("files.autoSaveDelay") as f64 / 1000.0;
            let due: Vec<usize> = self.tabs.iter().enumerate().filter(|(_, tb)| tb.doc().map(|d| d.dirty && d.path.is_some() && t - d.last_edit >= delay).unwrap_or(false)).map(|(i, _)| i).collect();
            for i in due {
                self.save_tab(i, false);
            }
            if self.tabs.iter().any(|tb| tb.doc().map(|d| d.dirty && d.path.is_some()).unwrap_or(false)) {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
        }

        // periodic: external file changes + explorer refresh + terminal exit
        if t - self.last_poll > 2.0 && self.window_focused {
            self.last_poll = t;
            let reload = self.settings.bool("files.reloadOnExternalChange");
            let mut msgs = Vec::new();
            for tab in self.tabs.iter_mut() {
                if let Some(d) = tab.doc_mut() {
                    if let Some(p) = d.path.clone() {
                        match std::fs::metadata(&p).and_then(|m| m.modified()) {
                            Ok(m) => {
                                if d.mtime.map(|x| x != m).unwrap_or(false) {
                                    if !d.dirty && reload {
                                        d.reload();
                                    } else {
                                        d.mtime = Some(m);
                                        msgs.push(format!("'{}' was changed on disk.", d.title()));
                                    }
                                }
                            }
                            Err(_) => {}
                        }
                    }
                }
            }
            for m in msgs {
                self.toast(m, Level::Warn);
            }
            self.explorer.refresh();
        }
        // `exit` in a shell: close it; the next Alt+T / Ctrl+` starts a fresh one
        let before = self.terminals.len();
        let mut i = 0;
        while i < self.terminals.len() {
            if self.terminals[i].ended() {
                let t = self.terminals.remove(i);
                if self.run_term == Some(t.id) {
                    self.run_term = None;
                }
            } else {
                i += 1;
            }
        }
        if self.terminals.len() != before {
            self.active_term = self.active_term.min(self.terminals.len().saturating_sub(1));
            if self.terminals.is_empty() {
                self.panel_visible = false;
                self.term_focus = false;
                self.tui.term_focus = false;
                if let Some(d) = self.active_doc_mut() {
                    d.focus = true;
                }
            }
        }
        if self.panel_visible && !self.terminals.is_empty() {
            // ConPTY sends nothing when the shell exits: look now and then
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        let mut watching = false;
        let mut tools_done = false;
        if let Some((m, err)) = self.updater.poll(&self.settings.str("update.skipVersion")) {
            self.toast(m, if err { Level::Error } else { Level::Info });
        }
        for (m, err) in self.tools_ui.poll() {
            self.toast(m, if err { Level::Error } else { Level::Info });
        }
        if let Some(t) = self.tools_term.and_then(|id| self.terminals.iter().find(|t| t.id == id)) {
            crate::tools::parse_log(&t.screen_text(), &mut self.tools_live);
        }
        for term in self.terminals.iter_mut() {
            if term.keep_open_message && !term.exit_seen {
                if term.is_alive() {
                    watching = true;
                } else {
                    // is_alive() printed the exit message; the terminal stays so it can be read
                    term.exit_seen = true;
                    tools_done |= self.tools_term == Some(term.id);
                }
            }
        }
        if tools_done {
            // new jdk/ and tools/ folders: put them on PATH without a restart
            self.tools_term = None;
            if let Some(t) = self.tools_log_term.and_then(|id| self.terminals.iter().find(|t| t.id == id)) {
                crate::tools::parse_log(&t.screen_text(), &mut self.tools_live);
            }
            self.tools_ui.refresh();
            if self.tools_ui.checked {
                self.tools_ui.start_check(&self.ctx);
            }
            crate::paths::setup_portable_env(&self.settings.str("java.home"), self.settings.bool("tools.portable"));
            if !self.java.running() && std::env::var("KAV_NOJAVA").is_err() {
                // a fresh jdk/: start the Java service (it also builds the completion index)
                self.java.start(&self.settings.str("java.home"), self.ctx.clone());
            }
            self.toast("Tools installed - KavIDE uses them right away.".to_string(), Level::Info);
        }
        if watching {
            // a finished child produces no output, so poll for its exit
            ctx.request_repaint_after(std::time::Duration::from_millis(400));
        }
    }

    // ------------------------------------------------------------ commands

    pub fn run_cmd(&mut self, ctx: &egui::Context, cmd: &str) {
        if commands::find(cmd).is_some() {
            *self.usage.entry(cmd.to_string()).or_insert(0) += 1;
        }
        let c = commands::find(cmd);
        if c.map(|c| c.editor_only).unwrap_or(false) {
            self.editor_cmds.push(cmd.to_string());
            return;
        }
        match cmd {
            "workbench.action.showCommands" => self.show_commands(),
            "workbench.action.quickOpen" => self.show_quick_open(""),
            "workbench.action.gotoLine" => {
                let max = self.active_doc().map(|d| d.lines_cache.1.len()).unwrap_or(0);
                self.palette.show_mode(Mode::GotoLine, Vec::new(), &format!("Type a line number between 1 and {max} to navigate to."), ":");
            }
            "workbench.action.gotoSymbol" => {
                let items = self.symbol_items();
                self.palette.show_mode(Mode::Symbols, items, "Go to symbol in editor", "@");
            }
            "workbench.action.files.newUntitledFile" => self.new_untitled(),
            "workbench.action.files.openFile" => self.pick_file(),
            "workbench.action.files.openFolder" => self.pick_folder(),
            "workbench.action.closeFolder" => self.close_folder(),
            "workbench.action.files.save" => {
                let a = self.active;
                if matches!(self.tabs.get(a).map(|t| &t.kind), Some(TabKind::Doc(_))) {
                    self.save_tab(a, false);
                }
            }
            "workbench.action.files.saveAs" => {
                let a = self.active;
                self.save_tab(a, true);
            }
            "workbench.action.files.saveAll" => self.save_all(true),
            "workbench.action.files.revert" => {
                if let Some(d) = self.active_doc_mut() {
                    d.reload();
                }
            }
            "workbench.action.closeActiveEditor" => {
                let a = self.active;
                self.close_tab(a, false);
            }
            "workbench.action.closeAllEditors" => {
                for i in (0..self.tabs.len()).rev() {
                    let dirty = self.tabs[i].doc().map(|d| d.dirty).unwrap_or(false);
                    if !dirty {
                        self.close_tab(i, true);
                    }
                }
            }
            "workbench.action.closeOtherEditors" => {
                let keep = self.tabs.get(self.active).map(|t| t.id);
                let ids: Vec<u64> = self.tabs.iter().filter(|t| Some(t.id) != keep && !t.doc().map(|d| d.dirty).unwrap_or(false)).map(|t| t.id).collect();
                for id in ids {
                    self.close_tab_id(id, true);
                }
                self.active = 0;
            }
            "workbench.action.reopenClosedEditor" => {
                if let Some(p) = self.closed.pop() {
                    self.open_file(&p, false);
                }
            }
            "workbench.action.nextEditor" => {
                if !self.tabs.is_empty() {
                    let n = (self.active + 1) % self.tabs.len();
                    self.set_active(n);
                }
            }
            "workbench.action.previousEditor" => {
                if !self.tabs.is_empty() {
                    let n = (self.active + self.tabs.len() - 1) % self.tabs.len();
                    self.set_active(n);
                }
            }
            "workbench.action.toggleSidebarVisibility" => self.side_visible = !self.side_visible,
            "workbench.action.toggleActivityBarVisibility" => {
                let v = !self.settings.bool("workbench.activityBar.visible");
                self.settings.set("workbench.activityBar.visible", json!(v));
            }
            "workbench.action.toggleStatusbarVisibility" => {
                let v = !self.settings.bool("workbench.statusBar.visible");
                self.settings.set("workbench.statusBar.visible", json!(v));
            }
            "workbench.view.explorer" => self.show_side(SideView::Explorer),
            "workbench.view.search" => {
                self.show_side(SideView::Search);
                self.search.focus = true;
                if let Some(d) = self.active_doc() {
                    let (a, b) = (d.sel.0.min(d.sel.1), d.sel.0.max(d.sel.1));
                    if a != b {
                        let t: String = d.text.chars().skip(a).take(b - a).collect();
                        if !t.contains('\n') {
                            self.search.query = t;
                        }
                    }
                }
            }
            "workbench.view.run" => self.show_side(SideView::Run),
            "workbench.view.outline" => {
                self.show_side(SideView::Explorer);
                self.explorer.outline_collapsed = false;
            }
            "kav.installTools" => self.install_tools(&[]),
            "kav.openTools" => self.open_tools(),
            "kav.checkUpdate" => {
                self.updater.check(ctx, true);
                self.toast("Looking for a new KavIDE version ...".to_string(), Level::Info);
            }
            "workbench.action.terminal.togglePosition" => {
                self.panel_right = !self.panel_right;
                self.panel_max = false;
                self.panel_visible = true;
                if self.terminals.is_empty() {
                    let cwd = self.workspace();
                    self.new_terminal(cwd);
                }
            }
            "workbench.action.togglePanel" => {
                self.panel_visible = !self.panel_visible;
                if self.panel_visible && self.terminals.is_empty() {
                    self.new_terminal(None);
                }
                self.term_focus = self.panel_visible;
            }
            "workbench.action.toggleMaximizedPanel" => {
                self.panel_max = !self.panel_max;
                self.panel_visible = true;
                if self.terminals.is_empty() {
                    self.new_terminal(None);
                }
            }
            "workbench.actions.view.problems" => self.show_problems(),
            "workbench.action.output.toggleOutput" => self.show_output(),
            "workbench.action.terminal.next" | "workbench.action.terminal.prev" => {
                let n = self.terminals.len();
                if n > 0 {
                    self.active_term = if cmd.ends_with("next") { (self.active_term + 1) % n } else { (self.active_term + n - 1) % n };
                    self.panel_visible = true;
                    self.term_focus = true;
                }
            }
            "workbench.view.designer" => self.show_side(SideView::Designer),
            "workbench.action.toggleFocusMode" => {
                self.focus_mode = !self.focus_mode;
                if self.focus_mode {
                    let k = self.kb.label("workbench.action.toggleFocusMode").unwrap_or_default();
                    self.toast(format!("Focus mode - {k} to leave"), Level::Info);
                }
                if let Some(d) = self.active_doc_mut() {
                    d.focus = true;
                    d.galley_cache = None;
                }
            }
            "workbench.action.cycleStatusBarStyle" => {
                let next = match self.settings.str("workbench.statusBar.style").as_str() {
                    "vscode" => "nvim",
                    "nvim" => "minimal",
                    _ => "vscode",
                };
                self.settings.set("workbench.statusBar.style", json!(next));
                self.settings.set("workbench.statusBar.visible", json!(true));
            }
            "workbench.action.nextTheme" | "workbench.action.previousTheme" => {
                let names = self.theme_names();
                let cur = self.settings.str("workbench.colorTheme");
                let i = names.iter().position(|n| *n == cur).unwrap_or(0);
                let n = names.len();
                let j = if cmd.ends_with("nextTheme") { (i + 1) % n } else { (i + n - 1) % n };
                self.settings.set("workbench.colorTheme", json!(names[j]));
                self.toast(format!("Theme: {}", names[j]), Level::Info);
            }
            "workbench.action.showCheatsheet" => self.cheatsheet.overlay = !self.cheatsheet.overlay,
            "workbench.action.cheatsheetWindow" => {
                self.cheatsheet.window = !self.cheatsheet.window;
                self.cheatsheet.overlay = false;
            }
            "editor.action.fontZoomReset" => self.settings.reset("editor.fontSize"),
            "workbench.action.terminal.toggleTerminal" => self.toggle_terminal(),
            "workbench.action.terminal.new" => {
                let cwd = self.workspace();
                self.new_terminal(cwd);
            }
            "workbench.action.terminal.kill" => {
                if self.active_term < self.terminals.len() {
                    let mut t = self.terminals.remove(self.active_term);
                    t.kill();
                    self.active_term = self.active_term.saturating_sub(1);
                    if self.terminals.is_empty() {
                        self.panel_visible = false;
                    }
                }
            }
            "workbench.action.terminal.clear" => {
                if let Some(t) = self.terminals.get_mut(self.active_term) {
                    t.clear();
                }
            }
            "workbench.action.openSettings" => self.open_settings_ui(),
            "workbench.action.openSettingsJson" => {
                let p = paths::settings_file();
                self.open_file(&p, false);
            }
            "workbench.action.openGlobalKeybindings" => {
                let p = paths::keybindings_file();
                if !p.exists() {
                    self.kb.reload();
                }
                self.open_file(&p, false);
            }
            "workbench.action.selectTheme" => self.show_theme_picker(),
            "workbench.action.openThemesFolder" => {
                let p = paths::themes();
                self.reveal_in_os(&p);
            }
            "workbench.action.createThemeFromCurrent" => {
                let name = format!("{} (Custom)", self.theme.name);
                let file = paths::themes().join(format!("{}.json", name.to_lowercase().replace([' ', '(', ')'], "-").replace("--", "-").trim_matches('-')));
                let src = self.theme.to_json(&name);
                match std::fs::write(&file, src) {
                    Ok(_) => {
                        self.reload_themes();
                        self.settings.set("workbench.colorTheme", json!(name));
                        let ctx2 = ctx.clone();
                        self.apply_settings(&ctx2);
                        self.open_file(&file, false);
                        self.toast("Theme created. Edit the colors and save the file to see the changes live.", Level::Info);
                    }
                    Err(e) => self.toast(format!("Could not write theme: {e}"), Level::Error),
                }
            }
            "workbench.action.reloadThemes" => {
                self.reload_themes();
                self.toast(format!("{} themes loaded.", self.themes.len()), Level::Info);
            }
            "workbench.action.zoomIn" | "workbench.action.zoomOut" | "workbench.action.zoomReset" => {
                let z = self.settings.float("window.zoomLevel");
                let nz = match cmd {
                    "workbench.action.zoomIn" => (z + 0.1).min(3.0),
                    "workbench.action.zoomOut" => (z - 0.1).max(0.5),
                    _ => 1.0,
                };
                self.settings.set("window.zoomLevel", json!((nz * 10.0).round() / 10.0));
            }
            "editor.action.fontZoomIn" | "editor.action.fontZoomOut" => {
                let f = self.settings.int("editor.fontSize");
                let nf = if cmd.ends_with("In") { f + 1 } else { f - 1 };
                self.settings.set("editor.fontSize", json!(nf.clamp(6, 72)));
            }
            "workbench.action.toggleFullScreen" => {
                let fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fs));
            }
            "editor.action.toggleWordWrap" => {
                let v = if self.settings.str("editor.wordWrap") == "on" { "off" } else { "on" };
                self.settings.set("editor.wordWrap", json!(v));
            }
            "editor.action.toggleMinimap" => {
                let v = !self.settings.bool("editor.minimap.enabled");
                self.settings.set("editor.minimap.enabled", json!(v));
            }
            "editor.action.toggleRenderWhitespace" => {
                let v = if self.settings.str("editor.renderWhitespace") == "none" { "all" } else { "none" };
                self.settings.set("editor.renderWhitespace", json!(v));
            }
            "editor.action.changeLanguageMode" => {
                let cur = self.active_doc().map(|d| d.lang.id).unwrap_or("");
                let items = highlight::LANGS.iter().map(|l| {
                    let mut it = PItem::new(l.id, l.name);
                    it.detail = format!("({})", l.id);
                    if l.id == cur {
                        it.separator = Some("current".into());
                    }
                    it
                }).collect();
                self.palette.show_mode(Mode::Languages, items, "Select Language Mode", "");
            }
            "workbench.action.showWelcomePage" => self.open_welcome(),
            "workbench.action.showShortcuts" => self.cheatsheet.overlay = true,
            "workbench.action.toggleTuiMode" => {
                if self.tui_active() {
                    self.tui_switch_to_gui();
                } else {
                    self.tui.started = false;
                    self.settings.set("workbench.mode", serde_json::json!("tui"));
                }
            }
            "workbench.action.openKeybindingsEditor" => {
                if self.controls.open {
                    self.controls.open = false;
                } else {
                    self.open_controls(ctx);
                }
            }
            "workbench.action.about" => {
                self.modal = Some(Modal {
                    kind: ModalKind::Info,
                    title: "Kav IDE".into(),
                    message: format!(
                        "Kav IDE {}\nA lightweight, Java-focused code editor written in Rust (egui).\n\nJDK: {}\nData folder: {}\n\nIcons: VS Code Codicons (CC BY 4.0).",
                        env!("CARGO_PKG_VERSION"),
                        paths::jdk_home(&self.settings.str("java.home")).map(|p| format!("{} ({})", p.display(), self.jdk_version.clone().unwrap_or_else(|| "starting...".into()))).unwrap_or_else(|| "not found".into()),
                        paths::data().display()
                    ),
                    input: None,
                    focus: false,
                    choice: String::new(),
                });
            }
            "workbench.action.quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            "workbench.action.revealDataFolder" => {
                let p = paths::data();
                self.reveal_in_os(&p);
            }
            "java.run" => self.run(),
            "run.file" => self.run_file(),
            "java.build" => {
                if !self.build_project(false) {
                    self.build(BuildThen::Nothing);
                }
            }
            "java.stop" => self.stop_run(),
            "java.newClass" => {
                let dir = self.explorer.target_folder().or_else(|| self.workspace()).or_else(|| self.active_doc().and_then(|d| d.path.as_ref()).and_then(|p| p.parent().map(Path::to_path_buf)));
                match dir {
                    Some(d) => self.ask_new_class(d),
                    None => self.toast("Open a folder first.", Level::Warn),
                }
            }
            "java.newProject" => self.ask_new_project("java"),
            "project.new" => {
                let lang = self.project_config().map(|(_, c)| c.language).unwrap_or_else(|| "java".into());
                self.ask_new_project(&lang);
            }
            "project.open" => self.pick_project(),
            "java.rebuildIndex" => {
                let _ = std::fs::remove_file(java::index_file());
                if !self.java.running() {
                    self.java.start(&self.settings.str("java.home"), ctx.clone());
                }
                self.index_job = self.java.index(&java::index_file());
                self.toast("Rebuilding the JDK completion index...", Level::Info);
            }
            "java.showJdk" => self.run_cmd(ctx, "workbench.action.about"),
            other => {
                self.toast(format!("Unknown command '{other}'"), Level::Warn);
            }
        }
    }

    pub fn ask_new_class(&mut self, dir: PathBuf) {
        self.modal = Some(Modal {
            kind: ModalKind::NewClass(dir.clone()),
            title: "New Java Class".into(),
            message: format!("Name of the new class in {}\n(prefix with 'interface ', 'enum ' or 'record ' for other types)", dir.display()),
            input: Some(String::new()),
            focus: true,
            choice: String::new(),
        });
    }

    pub fn show_side(&mut self, v: SideView) {
        if self.side == v && self.side_visible {
            // VS Code toggles when the active view's shortcut is pressed again
            self.side_visible = true;
        }
        self.side = v;
        self.side_visible = true;
    }

    pub fn show_commands(&mut self) {
        let mut items: Vec<PItem> = commands::COMMANDS
            .iter()
            .map(|c| {
                let mut it = PItem::new(c.id, c.title);
                it.right = self.kb.label(c.id).unwrap_or_default();
                it
            })
            .collect();
        items.sort_by(|a, b| a.label.cmp(&b.label));
        self.palette.show_mode(Mode::Commands, items, "Type the name of a command to run.", ">");
    }

    pub fn show_quick_open(&mut self, q: &str) {
        let mut items = Vec::new();
        let ws = self.workspace();
        // recently opened first
        let mut seen = std::collections::HashSet::new();
        for p in self.recent_files.iter() {
            if p.exists() && seen.insert(p.clone()) {
                items.push(file_item(p, ws.as_deref(), true));
            }
        }
        if let Some(root) = ws.as_ref() {
            let exclude = self.settings.list("files.exclude");
            let mut stack = vec![root.clone()];
            let mut count = 0;
            while let Some(d) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(&d) else { continue };
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if exclude.contains(&name) || name == "node_modules" || name == "target" || name == "out" || name == ".git" {
                        continue;
                    }
                    let p = e.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if seen.insert(p.clone()) {
                        items.push(file_item(&p, Some(root), false));
                        count += 1;
                    }
                }
                if count > 30000 {
                    break;
                }
            }
        }
        self.palette.show_mode(Mode::Files, items, "Search files by name (append : to go to line or > to run a command)", q);
    }

    pub fn show_theme_picker(&mut self) {
        let cur = self.settings.str("workbench.colorTheme");
        self.palette_theme_before = Some(cur.clone());
        let mut items: Vec<PItem> = Vec::new();
        for (dark, label) in [(false, "light themes"), (true, "dark themes")] {
            let mut first = true;
            for t in self.themes.iter().filter(|t| t.dark == dark) {
                let mut it = PItem::new(t.name.clone(), t.name.clone());
                if first {
                    it.separator = Some(label.into());
                    first = false;
                }
                if t.file.is_some() {
                    it.detail = "custom".into();
                }
                it.icon = icons::COLOR_MODE.into();
                items.push(it);
            }
        }
        self.palette.show_mode(Mode::Themes, items, "Select Color Theme (Up/Down Keys to Preview)", "");
        self.palette.select_id(&cur);
    }

    pub fn handle_palette(&mut self, ctx: &egui::Context, r: palette::Result) {
        match r {
            palette::Result::None => {}
            palette::Result::SwitchMode(m) => match m {
                Mode::Commands => {
                    let q = self.palette.query.clone();
                    self.show_commands();
                    self.palette.query = q;
                }
                Mode::Files => {
                    let q = self.palette.query.clone();
                    self.show_quick_open(&q);
                }
                Mode::GotoLine => {
                    let q = self.palette.query.clone();
                    let max = self.active_doc().map(|d| d.lines_cache.1.len()).unwrap_or(0);
                    self.palette.show_mode(Mode::GotoLine, Vec::new(), &format!("Type a line number between 1 and {max} to navigate to."), &q);
                }
                Mode::Symbols => {
                    let items = self.symbol_items();
                    self.palette.show_mode(Mode::Symbols, items, "Go to symbol in editor", "");
                }
                _ => {}
            },
            palette::Result::Preview(Mode::Themes, name) => {
                if let Some(mut t) = self.themes.iter().find(|t| t.name == name).cloned() {
                    t.apply_color_customizations(&self.settings.object("workbench.colorCustomizations"));
                    self.theme = t;
                    theme::apply_to_egui(ctx, &self.theme, self.settings.int("workbench.uiFontSize") as f32);
                    for tab in self.tabs.iter_mut() {
                        if let Some(d) = tab.doc_mut() {
                            d.galley_cache = None;
                        }
                    }
                    self.style_key = self.style_key.wrapping_add(1);
                }
            }
            palette::Result::Preview(_, _) => {}
            palette::Result::Cancel(Mode::Themes) => {
                self.palette_theme_before = None;
                self.apply_settings(ctx);
            }
            palette::Result::Cancel(_) => {}
            palette::Result::GotoLine(l, c) => {
                if let Some(d) = self.active_doc_mut() {
                    d.goto_line(l.saturating_sub(1), c.unwrap_or(1).saturating_sub(1));
                }
            }
            palette::Result::Accept(mode, id, _label) => match mode {
                Mode::Commands => self.run_cmd(ctx, &id),
                Mode::Files => {
                    self.open_file(Path::new(&id), false);
                }
                Mode::Themes => {
                    self.settings.set("workbench.colorTheme", json!(id));
                    self.apply_settings(ctx);
                }
                Mode::Languages => {
                    if let Some(d) = self.active_doc_mut() {
                        d.lang = highlight::by_id(&id);
                        d.rev += 1;
                        d.galley_cache = None;
                        d.hl.key = 0;
                    }
                }
                Mode::MainClass => self.run_main(&id),
                Mode::Symbols => {
                    if let Ok(pos) = id.parse::<usize>() {
                        if let Some(d) = self.active_doc_mut() {
                            d.select(pos, pos, true);
                        }
                    }
                }
                Mode::Pick(1) => {
                    let mut parts = id.splitn(3, '|');
                    let l: usize = parts.next().and_then(|x| x.parse().ok()).unwrap_or(1);
                    let c: usize = parts.next().and_then(|x| x.parse().ok()).unwrap_or(1);
                    if let Some(p) = parts.next() {
                        let p = PathBuf::from(p);
                        if p.is_file() {
                            if let Some(i) = self.open_file(&p, false) {
                                if let Some(d) = self.tabs[i].doc_mut() {
                                    d.goto_line(l.saturating_sub(1), c.saturating_sub(1));
                                }
                            }
                        }
                    }
                }
                Mode::Pick(3) => {
                    if id == "project-new" {
                        self.ask_new_project("java");
                    } else if id == "project-browse" {
                        self.pick_folder();
                    } else if let Some(p) = id.strip_prefix("project|") {
                        self.open_project(Path::new(p));
                    }
                }
                Mode::GotoLine | Mode::Pick(_) => {}
            },
        }
    }

    pub fn symbol_items(&self) -> Vec<PItem> {
        let Some(d) = self.active_doc() else { return Vec::new() };
        if d.lang.id != "java" {
            return Vec::new();
        }
        let info = java::parse_source(&d.text);
        info.symbols
            .iter()
            .map(|s| {
                let mut it = PItem::new(s.start.to_string(), format!("{}{}", "  ".repeat(s.depth), s.name));
                it.detail = s.detail.clone();
                it.icon = symbol_icon(s.kind).into();
                it.icon_color = Some(symbol_color(s.kind));
                it
            })
            .collect()
    }

    /// Ctrl+Click / F12
    pub fn goto_definition(&mut self, word: &str) {
        // 1. symbol in the current file
        if let Some(d) = self.active_doc() {
            if d.lang.id == "java" {
                let info = java::parse_source(&d.text);
                if let Some(s) = info.symbols.iter().find(|s| s.name == word) {
                    let pos = s.start;
                    if let Some(d) = self.active_doc_mut() {
                        d.select(pos, pos + word.chars().count(), true);
                    }
                    return;
                }
            }
        }
        // 2. class in the project
        let found = self.project.iter().find(|(_, s)| s.classes.iter().any(|c| c.simple == word)).map(|(p, _)| p.clone());
        if let Some(p) = found {
            if let Some(i) = self.open_file(&p, false) {
                if let Some(d) = self.tabs[i].doc_mut() {
                    let info = java::parse_source(&d.text);
                    if let Some(s) = info.symbols.iter().find(|s| s.name == word) {
                        let pos = s.start;
                        d.select(pos, pos, true);
                    }
                }
            }
            return;
        }
        // 3. member in a project file
        let found = self.project.iter().find_map(|(p, s)| s.symbols.iter().find(|x| x.name == word).map(|x| (p.clone(), x.start)));
        if let Some((p, pos)) = found {
            if let Some(i) = self.open_file(&p, false) {
                if let Some(d) = self.tabs[i].doc_mut() {
                    d.select(pos, pos, true);
                }
            }
        }
    }

    // ------------------------------------------------------------ session

    pub fn save_session(&self) {
        let files: Vec<Value> = self
            .tabs
            .iter()
            .filter_map(|t| t.doc())
            .filter_map(|d| d.path.as_ref().map(|p| json!({ "path": paths::to_portable(p), "cursor": d.sel.1 })))
            .collect();
        let active_path = self.active_doc().and_then(|d| d.path.as_ref()).map(|p| paths::to_portable(p));
        let win = self.ctx.input(|i| {
            let v = i.viewport();
            let r = v.inner_rect.unwrap_or(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0)));
            json!({ "x": r.left(), "y": r.top(), "w": r.width(), "h": r.height(), "maximized": v.maximized.unwrap_or(false) })
        });
        let st = json!({
            "folder": self.workspace().map(|p| paths::to_portable(&p)),
            "files": files,
            "active": active_path,
            "settingsOpen": self.tabs.iter().any(|t| matches!(t.kind, TabKind::Settings)),
            "sideVisible": self.side_visible,
            "panelVisible": self.panel_visible && !self.terminals.is_empty() || (self.panel_visible && self.panel_tab != PanelTab::Terminal),
            "sidebarWidth": self.sidebar_w,
            "panelHeight": self.panel_h,
            "panelRight": self.panel_right,
            "panelWidth": self.panel_w,
            "tuiTermRows": self.tui.term_rows,
            "tuiTermCols": self.tui.term_cols,
            "recentFolders": self.recent_folders.iter().map(|p| paths::to_portable(p)).collect::<Vec<_>>(),
            "recentFiles": self.recent_files.iter().map(|p| paths::to_portable(p)).collect::<Vec<_>>(),
            "expanded": self.explorer.expanded.iter().map(|p| paths::to_portable(p)).collect::<Vec<_>>(),
            "window": win,
        });
        let _ = std::fs::write(paths::state_file(), serde_json::to_string_pretty(&st).unwrap_or_default());
        let _ = std::fs::write(usage_file(), serde_json::to_string_pretty(&self.usage).unwrap_or_default());
    }

    fn restore_session(&mut self) {
        let Ok(txt) = std::fs::read_to_string(paths::state_file()) else { return };
        let Ok(st) = serde_json::from_str::<Value>(&txt) else { return };
        let strs = |k: &str| -> Vec<PathBuf> { st.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(paths::from_portable).collect()).unwrap_or_default() };
        self.recent_folders = strs("recentFolders").into_iter().filter(|p| p.exists()).collect();
        self.recent_files = strs("recentFiles");
        self.sidebar_w = st.get("sidebarWidth").and_then(Value::as_f64).unwrap_or(260.0) as f32;
        self.panel_h = (st.get("panelHeight").and_then(Value::as_f64).unwrap_or(260.0) as f32).max(160.0);
        self.panel_right = st.get("panelRight").and_then(Value::as_bool).unwrap_or(false);
        self.panel_w = (st.get("panelWidth").and_then(Value::as_f64).unwrap_or(520.0) as f32).max(260.0);
        self.tui.term_rows = st.get("tuiTermRows").and_then(Value::as_u64).unwrap_or(0) as usize;
        self.tui.term_cols = st.get("tuiTermCols").and_then(Value::as_u64).unwrap_or(0) as usize;
        self.side_visible = st.get("sideVisible").and_then(Value::as_bool).unwrap_or(true);
        if !self.settings.bool("window.restoreSession") {
            return;
        }
        if let Some(f) = st.get("folder").and_then(Value::as_str) {
            let p = paths::from_portable(f);
            if p.is_dir() {
                for e in strs("expanded") {
                    if e.starts_with(&p) && e.is_dir() {
                        self.explorer.expanded.insert(e);
                    }
                }
                self.open_folder(&p);
            }
        }
        if let Some(files) = st.get("files").and_then(Value::as_array) {
            for f in files {
                if let Some(p) = f.get("path").and_then(Value::as_str) {
                    let p = paths::from_portable(p);
                    if p.is_file() {
                        if let Some(i) = self.open_file(&p, false) {
                            let c = f.get("cursor").and_then(Value::as_u64).unwrap_or(0) as usize;
                            if let Some(d) = self.tabs[i].doc_mut() {
                                d.select(c, c, true);
                                d.focus = false;
                            }
                        }
                    }
                }
            }
        }
        if st.get("settingsOpen").and_then(Value::as_bool).unwrap_or(false) {
            self.open_settings_ui();
        }
        if let Some(a) = st.get("active").and_then(Value::as_str) {
            if let Some(i) = self.tabs.iter().position(|t| t.path().map(|p| p == paths::from_portable(a).as_path()).unwrap_or(false)) {
                self.active = i;
            }
        }
        if st.get("panelVisible").and_then(Value::as_bool).unwrap_or(false) {
            self.panel_visible = true;
            self.panel_tab = PanelTab::Terminal;
            self.new_terminal(None);
            self.term_focus = false;
        }
    }
}

pub fn strip_unc(p: PathBuf) -> PathBuf {
    let s = p.display().to_string();
    if let Some(r) = s.strip_prefix(r"\\?\") {
        if !r.starts_with("UNC") {
            return PathBuf::from(r);
        }
    }
    p
}

fn same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    let ca = std::fs::canonicalize(a).map(strip_unc).unwrap_or(a.to_path_buf());
    let cb = std::fs::canonicalize(b).map(strip_unc).unwrap_or(b.to_path_buf());
    ca == cb || ca.to_string_lossy().eq_ignore_ascii_case(&cb.to_string_lossy())
}

fn file_item(p: &Path, root: Option<&Path>, recent: bool) -> PItem {
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut it = PItem::new(p.display().to_string(), name.clone());
    let parent = p.parent().map(|x| paths::relative(x, root)).unwrap_or_default();
    it.detail = parent;
    let (ic, col) = icons::file_icon(&name);
    it.icon = ic.into();
    it.icon_color = Some(col);
    if recent {
        it.separator = Some("recently opened".into());
    }
    it
}

pub fn symbol_icon(kind: &str) -> &'static str {
    match kind {
        "class" => icons::SYMBOL_CLASS,
        "interface" => icons::SYMBOL_INTERFACE,
        "enum" => icons::SYMBOL_ENUM,
        "method" | "constructor" => icons::SYMBOL_METHOD,
        "field" => icons::SYMBOL_FIELD,
        _ => icons::SYMBOL_VARIABLE,
    }
}

pub fn symbol_color(kind: &str) -> egui::Color32 {
    match kind {
        "class" | "enum" => egui::Color32::from_rgb(0xee, 0x9d, 0x28),
        "interface" | "field" => egui::Color32::from_rgb(0x75, 0xbe, 0xff),
        "method" | "constructor" => egui::Color32::from_rgb(0xb1, 0x80, 0xd7),
        _ => egui::Color32::GRAY,
    }
}

fn egui_extras_install(_ctx: &egui::Context) {}

pub use explorer::Action as ExplorerAction;

fn usage_file() -> PathBuf {
    paths::state_file().with_file_name("usage.json")
}

fn load_usage() -> HashMap<String, u32> {
    std::fs::read_to_string(usage_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

