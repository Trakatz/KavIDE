//! Workbench layout: title bar, activity bar, side bar, editor area, panel, status bar.

use crate::app::*;
use crate::editor::{self, Env};
use crate::explorer::{self, EditKind};
use crate::java::Severity;
use crate::search;
use crate::settings_ui;
use crate::theme::Theme;
use crate::{commands, icons, paths};
use egui::{Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use std::path::{Path, PathBuf};

pub const TITLE_H: f32 = 32.0;
const ACTIVITY_W: f32 = 46.0;
pub const STATUS_H: f32 = 22.0;
pub const TABS_H: f32 = 35.0;

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// A flat icon button (codicon), VS Code style.
pub fn icon_button(ui: &mut egui::Ui, theme: &Theme, icon: &str, tip: &str, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size + 8.0), Sense::click());
    let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
    if hov > 0.0 {
        ui.painter().rect_filled(rect, CornerRadius::same(4), theme.c("toolbar.hoverBackground").gamma_multiply(hov));
    }
    let col = crate::workbench::mix(theme.c("icon.foreground"), theme.c("foreground"), hov);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, icon_font(size), col);
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

fn section_header(ui: &mut egui::Ui, theme: &Theme, title: &str, collapsed: &mut bool, actions: impl FnOnce(&mut egui::Ui)) {
    let h = 24.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    let fg = theme.c("sideBarSectionHeader.foreground");
    let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
    if hov > 0.0 {
        ui.painter().rect_filled(rect.shrink2(Vec2::new(4.0, 1.0)), CornerRadius::same(5), theme.c("list.hoverBackground").gamma_multiply(hov * 0.6));
    }
    let ic = if *collapsed { icons::CHEVRON_RIGHT } else { icons::CHEVRON_DOWN };
    ui.painter().text(Pos2::new(rect.left() + 18.0, rect.center().y), Align2::CENTER_CENTER, ic, icon_font(14.0), fg);
    ui.painter().text(Pos2::new(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, title, FontId::new(11.5, crate::fonts::bold()), fg);
    if resp.clicked() {
        *collapsed = !*collapsed;
    }
    if resp.hovered() || ui.rect_contains_pointer(rect) {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(4.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
        child.spacing_mut().item_spacing.x = 0.0;
        actions(&mut child);
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let c = if self.settings.str("workbench.layout.style") != "flat" { self.theme.c("titleBar.activeBackground") } else { self.theme.c("editor.background") };
        [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0]
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        raw.events.extend(self.inject.drain(..));
        // scripted runs (self test / demo recording) happen in the background:
        // behave like the focused window so caret and suggestions show up
        if self.selftest.is_some() {
            raw.focused = true;
            let id = raw.viewport_id;
            if let Some(v) = raw.viewports.get_mut(&id) {
                v.focused = Some(true);
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_session();
        self.java.stop();
        for t in self.terminals.iter_mut() {
            t.kill();
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.settings.version != self.applied_version {
            self.apply_settings(ctx);
        }
        // cached text layouts are bound to the font atlas: redo them after a font change
        // or when egui had to start a fresh atlas (it does so when the old one is full)
        let fill = ctx.fonts(|f| f.font_atlas_fill_ratio());
        if self.fonts_dirty > 0 || fill + 0.05 < self.atlas_fill {
            self.fonts_dirty = self.fonts_dirty.saturating_sub(1);
            self.style_key = self.style_key.wrapping_add(0x51ed_270b).rotate_left(3);
        }
        self.atlas_fill = fill;
        self.window_focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        self.poll(ctx);
        self.search.poll();
        if let Some(mut st) = self.selftest.take() {
            st.tick(self, ctx);
            self.selftest = Some(st);
        }

        // ---- close request
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            let dirty = self.tabs.iter().filter(|t| t.doc().map(|d| d.dirty).unwrap_or(false)).count();
            if dirty > 0 && self.tui_active() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.tui.msg = Some((format!("E37: {dirty} buffer(s) not saved  (:wa saves all, :qa! quits anyway)"), true));
            } else if dirty > 0 {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.modal = Some(Modal {
                    kind: ModalKind::QuitDirty,
                    title: "Kav IDE".into(),
                    message: format!("Do you want to save the changes to {dirty} file(s) before closing?\n\nYour changes will be lost if you don't save them."),
                    input: None,
                    focus: true,
                    choice: String::new(),
                });
            } else {
                self.save_session();
            }
        }

        // ---- TUI mode: the whole window is a character grid, keys are handled there
        if self.tui_active() {
            self.tui_update(ctx);
            let cmds: Vec<String> = self.pending_cmds.drain(..).collect();
            for c in cmds {
                self.run_cmd(ctx, &c);
            }
            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            if self.custom_titlebar && !maximized {
                resize_borders(ctx);
            }
            return;
        }
        self.tui.started = false;

        // ---- keybindings (the Controls screen may be waiting for a new key)
        self.controls_capture(ctx);
        if self.modal.is_none() && !self.palette.open {
            let cmds = self.kb.process(ctx, self.editor_focused && !self.term_focus);
            self.pending_cmds.extend(cmds);
        } else if self.modal.is_none() {
            // palette open: only allow re-opening/switching commands
            let cmds = self.kb.process(ctx, false);
            for c in cmds {
                if c == "workbench.action.showCommands" || c == "workbench.action.quickOpen" {
                    self.pending_cmds.push(c);
                }
            }
        }
        let cmds: Vec<String> = self.pending_cmds.drain(..).collect();
        for c in cmds {
            self.run_cmd(ctx, &c);
        }

        let theme = self.theme.clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));

        // ---- title bar
        let flat = self.settings.str("workbench.layout.style") == "flat" || self.focus_mode;
        egui::TopBottomPanel::top("titlebar")
            .exact_height(TITLE_H)
            .show_separator_line(flat)
            .frame(Frame::new().fill(if self.window_focused { theme.c("titleBar.activeBackground") } else { theme.c("titleBar.inactiveBackground") }))
            .show(ctx, |ui| self.title_bar(ui, &theme, maximized));

        self.wheel_zoom(ctx);
        let focus = self.focus_mode;

        // ---- status bar (three styles: vscode / nvim / minimal)
        let show_status = self.settings.bool("workbench.statusBar.visible") && !(focus && self.settings.bool("workbench.focusMode.hideStatusBar"));
        if show_status {
            let style = self.settings.str("workbench.statusBar.style");
            let ufs = self.settings.int("workbench.uiFontSize") as f32;
            let (h, fill) = match style.as_str() {
                "nvim" => ((ufs * 1.9).round().max(STATUS_H), Color32::TRANSPARENT),
                "minimal" => ((ufs * 1.55).round().max(STATUS_H - 2.0), theme.c("editor.background")),
                _ => (STATUS_H, theme.c("statusBar.background")),
            };
            egui::TopBottomPanel::bottom("statusbar").exact_height(h).frame(Frame::new().fill(fill)).show(ctx, |ui| match style.as_str() {
                "nvim" => self.status_nvim(ui, &theme),
                "minimal" => self.status_minimal(ui, &theme),
                _ => self.status_bar(ui, &theme),
            });
        }

        // ---- layout: floating rounded cards on the window "chrome" (or classic flat panels)
        let cards = self.settings.str("workbench.layout.style") != "flat" && !focus;
        let gap = if cards { self.settings.int("workbench.layout.gap") as f32 } else { 0.0 };
        let radius = if cards { self.settings.int("workbench.layout.radius") as f32 } else { 0.0 };
        let chrome = if self.window_focused { theme.c("titleBar.activeBackground") } else { theme.c("titleBar.inactiveBackground") };
        let card_border = if cards { theme.c("panel.border").gamma_multiply(0.8) } else { Color32::TRANSPARENT };
        let half = (gap / 2.0).floor() as i8;
        let g8 = gap as i8;

        // ---- activity bar + side bar
        let right = self.settings.str("workbench.sideBar.location") == "right";
        if self.settings.bool("workbench.activityBar.visible") && !(focus && self.settings.bool("workbench.focusMode.hideActivityBar")) {
            let p = if right { egui::SidePanel::right("activitybar") } else { egui::SidePanel::left("activitybar") };
            let fill = if cards { chrome } else { theme.c("activityBar.background") };
            p.exact_width(ACTIVITY_W).resizable(false).show_separator_line(!cards).frame(Frame::new().fill(fill)).show(ctx, |ui| self.activity_bar(ui, &theme));
        }
        // a little air between the title bar and the cards
        let top = if cards { g8 } else { 0 };
        let side_margin = if right { Margin { left: half, right: g8, top, bottom: g8 } } else { Margin { left: 0, right: half, top, bottom: g8 } };
        let side_open = self.side_visible && !focus;
        let side_t = ctx.animate_bool_with_time(Id::new("sidebar-open"), side_open, self.anim);
        if side_open && side_t >= 1.0 {
            let p = if right { egui::SidePanel::right("sidebar") } else { egui::SidePanel::left("sidebar") };
            let r = p
                .default_width(self.sidebar_w)
                .width_range(170.0..=700.0)
                .resizable(true)
                .show_separator_line(!cards)
                .frame(Frame::new().fill(if cards { chrome } else { theme.c("sideBar.background") }).inner_margin(side_margin))
                .show(ctx, |ui| {
                    let r = ui.max_rect();
                    ui.painter().rect_filled(r, CornerRadius::same(radius as u8), theme.c("sideBar.background"));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(Layout::top_down(Align::Min)));
                    child.set_clip_rect(r.intersect(ui.clip_rect()));
                    self.side_bar(&mut child, &theme);
                    ui.allocate_rect(r, Sense::hover());
                    crate::workbench::card_edges(ui.painter(), r, radius, chrome, card_border);
                });
            self.sidebar_w = r.response.rect.width();
        } else if side_t > 0.0 {
            // sliding in/out: an empty panel of growing width (content appears when fully open)
            let p = if right { egui::SidePanel::right("sidebar-anim") } else { egui::SidePanel::left("sidebar-anim") };
            p.exact_width((self.sidebar_w * crate::workbench::ease_out(side_t)).max(1.0))
                .resizable(false)
                .show_separator_line(false)
                .frame(Frame::new().fill(if cards { chrome } else { theme.c("sideBar.background") }).inner_margin(side_margin))
                .show(ctx, |ui| {
                    let r = ui.max_rect();
                    ui.painter().rect_filled(r, CornerRadius::same(radius as u8), theme.c("sideBar.background"));
                    crate::workbench::card_edges(ui.painter(), r, radius, chrome, card_border);
                });
        }

        // ---- editor area
        let side_shown = side_t > 0.0;
        let act_shown = self.settings.bool("workbench.activityBar.visible") && !(focus && self.settings.bool("workbench.focusMode.hideActivityBar"));
        let near = if side_shown { half } else if act_shown { 0 } else { g8 };
        let ed_margin = if right { Margin { left: g8, right: near, top, bottom: g8 } } else { Margin { left: near, right: g8, top, bottom: g8 } };
        let central = egui::CentralPanel::default().frame(Frame::new().fill(if cards { chrome } else { theme.c("editor.background") }).inner_margin(if cards { ed_margin } else { Margin::ZERO })).show(ctx, |ui| {
            let r = ui.max_rect();
            if cards {
                ui.painter().rect_filled(r, CornerRadius::same(radius as u8), theme.c("editor.background"));
            }
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(Layout::top_down(Align::Min)));
            child.set_clip_rect(r.intersect(ui.clip_rect()));
            self.editor_area(&mut child, &theme);
            if cards {
                crate::workbench::card_edges(ui.painter(), r, radius, chrome, card_border);
            }
            r
        });
        self.editor_rect = central.inner;
        if self.focus_mode {
            self.focus_exit_button(ctx, &theme);
        }

        // ---- floating shell (translucent sheet over the editor)
        let shell_t = ctx.animate_bool_with_time(Id::new("shell-open"), self.panel_visible, self.anim * 1.3);
        if shell_t > 0.0 {
            self.shell_overlay(ctx, &theme, shell_t);
        } else {
            self.term_rect = Rect::NOTHING;
        }
        if !self.panel_visible {
            self.term_focus = false;
        }
        // when the shell takes the keyboard, the editor must let go of it
        let prev_id = Id::new("kav-term-focus-prev");
        let was = ctx.data(|d| d.get_temp::<bool>(prev_id).unwrap_or(false));
        if self.term_focus && !was {
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
            self.editor_focused = false;
        }
        ctx.data_mut(|d| d.insert_temp(prev_id, self.term_focus));

        // ---- overlays
        let r = self.palette.ui(ctx, &theme, TITLE_H + 6.0);
        self.handle_palette(ctx, r);
        self.cheatsheet_ui(ctx, &theme);
        self.controls_ui(ctx, &theme);
        self.modal_ui(ctx, &theme);
        self.new_project_ui(ctx, &theme);
        self.edit_project_ui(ctx, &theme);
        self.update_ui(ctx, &theme);
        self.toasts_ui(ctx, &theme);
        self.drop_ui(ctx, &theme);
        if self.custom_titlebar && !maximized && !fullscreen {
            resize_borders(ctx);
        }
        // periodic session save is cheap; do it when focus is lost
        if !self.window_focused && self.last_poll > 0.0 && ctx.input(|i| i.time) - self.last_poll > 1.5 {
            self.last_poll = ctx.input(|i| i.time);
            self.save_session();
        }
    }
}

impl App {
    // ================================================================ title bar
    fn title_bar(&mut self, ui: &mut egui::Ui, theme: &Theme, maximized: bool) {
        let rect = ui.max_rect();
        let fg = if self.window_focused { theme.c("titleBar.activeForeground") } else { theme.c("titleBar.inactiveForeground") };
        // drag area (whole bar, below the widgets)
        let drag = ui.interact(rect, Id::new("title-drag"), Sense::click_and_drag());
        if self.custom_titlebar {
            if drag.double_clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            } else if drag.drag_started_by(egui::PointerButton::Primary) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        // ---- command bar in the middle (replaces the window title)
        let file = self.tabs.get(self.active).map(|t| {
            let dirty = t.doc().map(|d| d.dirty).unwrap_or(false);
            format!("{}{}", t.title(), if dirty { " ●" } else { "" })
        });
        let folder = self.workspace().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()));
        let bar_w = (rect.width() * 0.34).clamp(240.0, 520.0);
        let bar = Rect::from_center_size(rect.center(), Vec2::new(bar_w, (TITLE_H - 9.0).max(20.0)));
        let bresp = ui.interact(bar, Id::new("command-bar"), Sense::click());
        let bh = ui.ctx().animate_bool(bresp.id, bresp.hovered());
        let input_bg = theme.c("input.background");
        let base_bg = if self.window_focused { theme.c("titleBar.activeBackground") } else { theme.c("titleBar.inactiveBackground") };
        ui.painter().rect_filled(bar, CornerRadius::same(7), crate::workbench::mix(crate::workbench::mix(base_bg, input_bg, 0.55), input_bg, bh));
        ui.painter().rect_stroke(bar, CornerRadius::same(7), Stroke::new(1.0, crate::workbench::mix(theme.c("widget.border").gamma_multiply(0.6), theme.c("focusBorder"), bh * 0.6)), egui::StrokeKind::Inside);
        let muted = theme.c("descriptionForeground");
        ui.painter().text(Pos2::new(bar.left() + 14.0, bar.center().y), Align2::CENTER_CENTER, icons::SEARCH, icon_font(13.0), muted);
        let label = match (&file, &folder) {
            (Some(f), Some(d)) => format!("{f}  ·  {d}"),
            (Some(f), None) => f.clone(),
            (None, Some(d)) => d.clone(),
            _ => "Search files and commands".into(),
        };
        let g = ui.painter().layout_no_wrap(label, FontId::proportional(12.5), fg);
        let gx = (bar.center().x - g.size().x / 2.0).max(bar.left() + 28.0);
        ui.painter().with_clip_rect(bar.shrink2(Vec2::new(26.0, 0.0))).galley(Pos2::new(gx, bar.center().y - g.size().y / 2.0), g, fg);
        if let Some(k) = self.kb.label("workbench.action.quickOpen") {
            if bar_w > 320.0 {
                ui.painter().text(Pos2::new(bar.right() - 10.0, bar.center().y), Align2::RIGHT_CENTER, k, FontId::proportional(11.0), muted.gamma_multiply(0.8 + 0.2 * bh));
            }
        }
        if bresp.on_hover_text("Go to file  ·  type > for commands").clicked() {
            self.pending_cmds.push("workbench.action.quickOpen".into());
        }

        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(6.0);
            ui.style_mut().visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            ui.visuals_mut().override_text_color = Some(fg);
            // one compact menu instead of File / Edit / Selection / View / Go / Run / Terminal / Help
            // menu::bar takes the full width - give it just the room for the one button
            ui.allocate_ui(Vec2::new(34.0, TITLE_H), |ui| egui::menu::bar(ui, |ui| {
                ui.spacing_mut().button_padding = Vec2::new(8.0, 4.0);
                let mk = self.kb.label("workbench.action.showMenu").map(|k| format!(" ({k})")).unwrap_or_default();
                let r = ui.menu_button(RichText::new(icons::MENU).font(icon_font(16.0)), |ui| {
                    ui.set_min_width(200.0);
                    self.menus(ui);
                });
                r.response.on_hover_text(format!("Menu{mk}"));
            }));
            ui.add_space(4.0);
            ui.label(RichText::new(icons::COFFEE).font(icon_font(15.0)).color(theme.c("activityBarBadge.background")));
            ui.add_space(6.0);
            ui.label(RichText::new("Kav").size(12.5).color(fg.gamma_multiply(0.85)));
            if self.custom_titlebar {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let btn = |ui: &mut egui::Ui, icon: &str, close: bool| -> egui::Response {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(46.0, TITLE_H), Sense::click());
                        if resp.hovered() {
                            let bg = if close { Color32::from_rgb(0xe8, 0x11, 0x23) } else { Color32::from_white_alpha(22) };
                            ui.painter().rect_filled(r, 0.0, bg);
                        }
                        let c = if resp.hovered() && close { Color32::WHITE } else { fg };
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, icon, icon_font(16.0), c);
                        resp
                    };
                    if btn(ui, icons::CHROME_CLOSE, true).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    let mx = if maximized { icons::CHROME_RESTORE } else { icons::CHROME_MAXIMIZE };
                    if btn(ui, mx, false).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                    }
                    if btn(ui, icons::CHROME_MINIMIZE, false).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                    ui.add_space(8.0);
                    // layout toggles
                    let side = if self.side_visible { icons::LAYOUT_SIDEBAR } else { icons::LAYOUT_SIDEBAR_OFF };
                    let pan = if self.panel_visible { icons::LAYOUT_PANEL } else { icons::LAYOUT_PANEL_OFF };
                    if icon_button(ui, theme, pan, "Toggle Panel (Ctrl+J)", 15.0).clicked() {
                        self.pending_cmds.push("workbench.action.togglePanel".into());
                    }
                    if icon_button(ui, theme, side, "Toggle Sidebar (Alt+B)", 15.0).clicked() {
                        self.pending_cmds.push("workbench.action.toggleSidebarVisibility".into());
                    }
                    ui.add_space(6.0);
                    let tk = self.kb.label("workbench.action.toggleTuiMode").unwrap_or_default();
                    if icon_button(ui, theme, icons::TERMINAL, &format!("Terminal Mode / nvim-style TUI ({tk})"), 15.0).clicked() {
                        self.pending_cmds.push("workbench.action.toggleTuiMode".into());
                    }
                    let fk = self.kb.label("workbench.action.toggleFocusMode").unwrap_or_default();
                    let eye = icon_button(ui, theme, icons::EYE, &format!("Focus Mode ({fk})"), 15.0);
                    if self.focus_mode {
                        ui.painter().rect_stroke(eye.rect.shrink(1.0), CornerRadius::same(4), Stroke::new(1.0, theme.c("focusBorder")), egui::StrokeKind::Inside);
                    }
                    if eye.clicked() {
                        self.pending_cmds.push("workbench.action.toggleFocusMode".into());
                    }
                    let ck = self.kb.label("workbench.action.showCheatsheet").unwrap_or_default();
                    if icon_button(ui, theme, icons::QUESTION, &format!("Keyboard Shortcuts Cheatsheet ({ck})"), 15.0).clicked() {
                        self.pending_cmds.push("workbench.action.showCheatsheet".into());
                    }
                });
            }
        });
    }

    fn menu_item(&mut self, ui: &mut egui::Ui, label: &str, cmd: &str) {
        let key = self.kb.label(cmd).unwrap_or_default();
        let w = ui.available_width().max(230.0);
        let resp = ui.add(egui::Button::new(label).shortcut_text(key).min_size(Vec2::new(w, 0.0)));
        if resp.clicked() {
            self.pending_cmds.push(cmd.to_string());
            ui.close_menu();
        }
    }

    fn inject_key(&mut self, key: egui::Key, shift: bool) {
        let m = egui::Modifiers { ctrl: true, command: true, shift, ..Default::default() };
        self.inject.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m });
        self.inject.push(egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: m });
        if let Some(d) = self.active_doc_mut() {
            d.focus = true;
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        // menu::bar resets spacing; give the top-level labels room to breathe
        ui.spacing_mut().button_padding = Vec2::new(9.0, 4.0);
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.menu_button("File", |ui| {
            self.menu_item(ui, "New Text File", "workbench.action.files.newUntitledFile");
            self.menu_item(ui, "New Java Class...", "java.newClass");
            self.menu_item(ui, "New Project...", "project.new");
            self.menu_item(ui, "Open Project...", "project.open");
            ui.separator();
            self.menu_item(ui, "Open File...", "workbench.action.files.openFile");
            self.menu_item(ui, "Open Folder...", "workbench.action.files.openFolder");
            ui.menu_button("Open Recent", |ui| {
                let folders = self.recent_folders.clone();
                let files = self.recent_files.clone();
                for f in folders.iter().take(10) {
                    if ui.button(f.display().to_string()).clicked() {
                        self.open_folder(f);
                        ui.close_menu();
                    }
                }
                if !folders.is_empty() && !files.is_empty() {
                    ui.separator();
                }
                for f in files.iter().take(10) {
                    if ui.button(f.display().to_string()).clicked() {
                        self.open_file(f, false);
                        ui.close_menu();
                    }
                }
                if folders.is_empty() && files.is_empty() {
                    ui.label("No recent items");
                }
            });
            ui.separator();
            self.menu_item(ui, "Save", "workbench.action.files.save");
            self.menu_item(ui, "Save As...", "workbench.action.files.saveAs");
            self.menu_item(ui, "Save All", "workbench.action.files.saveAll");
            ui.separator();
            let mut auto = self.settings.str("files.autoSave") != "off";
            if ui.checkbox(&mut auto, "Auto Save").clicked() {
                self.settings.set("files.autoSave", serde_json::json!(if auto { "afterDelay" } else { "off" }));
                ui.close_menu();
            }
            ui.menu_button("Preferences", |ui| {
                self.menu_item(ui, "Settings", "workbench.action.openSettings");
                self.menu_item(ui, "Settings (JSON)", "workbench.action.openSettingsJson");
                self.menu_item(ui, "Controls (Shortcuts)", "workbench.action.openKeybindingsEditor");
            self.menu_item(ui, "Tools (Java & languages)", "kav.openTools");
                self.menu_item(ui, "Keybindings (JSON)", "workbench.action.openGlobalKeybindings");
                ui.separator();
                self.menu_item(ui, "Color Theme", "workbench.action.selectTheme");
                self.menu_item(ui, "Create Theme From Current", "workbench.action.createThemeFromCurrent");
                self.menu_item(ui, "Open Themes Folder", "workbench.action.openThemesFolder");
                self.menu_item(ui, "Reload Themes", "workbench.action.reloadThemes");
            });
            ui.separator();
            self.menu_item(ui, "Revert File", "workbench.action.files.revert");
            self.menu_item(ui, "Close Editor", "workbench.action.closeActiveEditor");
            self.menu_item(ui, "Close Folder", "workbench.action.closeFolder");
            ui.separator();
            self.menu_item(ui, "Exit", "workbench.action.quit");
        });
        ui.menu_button("Edit", |ui| {
            let w = ui.available_width().max(230.0);
            self.menu_item(ui, "Undo", "undo");
            self.menu_item(ui, "Redo", "redo");
            ui.separator();
            if ui.add(egui::Button::new("Cut").shortcut_text("Ctrl+X").min_size(Vec2::new(w, 0.0))).clicked() {
                self.inject.push(egui::Event::Cut);
                ui.close_menu();
            }
            if ui.add(egui::Button::new("Copy").shortcut_text("Ctrl+C").min_size(Vec2::new(w, 0.0))).clicked() {
                self.inject.push(egui::Event::Copy);
                ui.close_menu();
            }
            if ui.add(egui::Button::new("Paste").shortcut_text("Ctrl+V").min_size(Vec2::new(w, 0.0))).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                ui.close_menu();
            }
            ui.separator();
            self.menu_item(ui, "Find", "actions.find");
            self.menu_item(ui, "Replace", "editor.action.startFindReplaceAction");
            self.menu_item(ui, "Find in Files", "workbench.view.search");
            ui.separator();
            self.menu_item(ui, "Toggle Line Comment", "editor.action.commentLine");
            self.menu_item(ui, "Toggle Block Comment", "editor.action.blockComment");
            self.menu_item(ui, "Format Document", "editor.action.formatDocument");
        });
        ui.menu_button("Selection", |ui| {
            let w = ui.available_width().max(230.0);
            if ui.add(egui::Button::new("Select All").shortcut_text("Ctrl+A").min_size(Vec2::new(w, 0.0))).clicked() {
                self.inject_key(egui::Key::A, false);
                ui.close_menu();
            }
            self.menu_item(ui, "Copy Line Up", "editor.action.copyLinesUpAction");
            self.menu_item(ui, "Copy Line Down", "editor.action.copyLinesDownAction");
            self.menu_item(ui, "Move Line Up", "editor.action.moveLinesUpAction");
            self.menu_item(ui, "Move Line Down", "editor.action.moveLinesDownAction");
            self.menu_item(ui, "Add Next Occurrence", "editor.action.addSelectionToNextFindMatch");
            self.menu_item(ui, "Go to Bracket", "editor.action.jumpToBracket");
        });
        ui.menu_button("View", |ui| {
            self.menu_item(ui, "Command Palette...", "workbench.action.showCommands");
            self.menu_item(ui, "Open View: Explorer", "workbench.view.explorer");
            self.menu_item(ui, "Open View: Search", "workbench.view.search");
            self.menu_item(ui, "Open View: Run", "workbench.view.run");
            ui.separator();
            self.menu_item(ui, "Terminal Mode (TUI)", "workbench.action.toggleTuiMode");
            ui.separator();
            self.menu_item(ui, "Check for Updates", "kav.checkUpdate");
            ui.menu_button("Appearance", |ui| {
                self.menu_item(ui, "Full Screen", "workbench.action.toggleFullScreen");
                self.menu_item(ui, "Primary Side Bar", "workbench.action.toggleSidebarVisibility");
                self.menu_item(ui, "Activity Bar", "workbench.action.toggleActivityBarVisibility");
                self.menu_item(ui, "Status Bar", "workbench.action.toggleStatusbarVisibility");
                self.menu_item(ui, "Panel", "workbench.action.togglePanel");
                self.menu_item(ui, "Maximize Panel", "workbench.action.toggleMaximizedPanel");
                ui.separator();
                self.menu_item(ui, "Minimap", "editor.action.toggleMinimap");
                self.menu_item(ui, "Render Whitespace", "editor.action.toggleRenderWhitespace");
                ui.separator();
                self.menu_item(ui, "Zoom In", "workbench.action.zoomIn");
                self.menu_item(ui, "Zoom Out", "workbench.action.zoomOut");
                self.menu_item(ui, "Reset Zoom", "workbench.action.zoomReset");
            });
            ui.separator();
            self.menu_item(ui, "Problems", "workbench.actions.view.problems");
            self.menu_item(ui, "Output", "workbench.action.output.toggleOutput");
            self.menu_item(ui, "Terminal", "workbench.action.terminal.toggleTerminal");
            ui.separator();
            self.menu_item(ui, "Word Wrap", "editor.action.toggleWordWrap");
            self.menu_item(ui, "Change Language Mode", "editor.action.changeLanguageMode");
        });
        ui.menu_button("Go", |ui| {
            self.menu_item(ui, "Go to File...", "workbench.action.quickOpen");
            self.menu_item(ui, "Go to Symbol in Editor...", "workbench.action.gotoSymbol");
            self.menu_item(ui, "Go to Line/Column...", "workbench.action.gotoLine");
            self.menu_item(ui, "Go to Definition", "editor.action.goToDeclaration");
            ui.separator();
            self.menu_item(ui, "Next Editor", "workbench.action.nextEditor");
            self.menu_item(ui, "Previous Editor", "workbench.action.previousEditor");
        });
        ui.menu_button("Run", |ui| {
            self.menu_item(ui, "Run", "java.run");
            self.menu_item(ui, "Run Active File", "run.file");
            self.menu_item(ui, "Build Workspace", "java.build");
            self.menu_item(ui, "Stop", "java.stop");
            ui.separator();
            self.menu_item(ui, "Rebuild JDK Completion Index", "java.rebuildIndex");
        });
        ui.menu_button("Terminal", |ui| {
            self.menu_item(ui, "New Terminal", "workbench.action.terminal.new");
            self.menu_item(ui, "Toggle Terminal", "workbench.action.terminal.toggleTerminal");
            self.menu_item(ui, "Kill Terminal", "workbench.action.terminal.kill");
            self.menu_item(ui, "Clear Terminal", "workbench.action.terminal.clear");
        });
        ui.menu_button("Help", |ui| {
            self.menu_item(ui, "Welcome", "workbench.action.showWelcomePage");
            self.menu_item(ui, "All Commands / Shortcuts", "workbench.action.showShortcuts");
            self.menu_item(ui, "Open Data Folder", "workbench.action.revealDataFolder");
            ui.separator();
            self.menu_item(ui, "About", "workbench.action.about");
        });
    }

    // ================================================================ activity bar
    fn activity_bar(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        ui.add_space(6.0);
        let views = [
            (SideView::Explorer, icons::FILES, "Explorer (Alt+1)"),
            (SideView::Search, icons::SEARCH, "Search (Alt+2)"),
            (SideView::Run, icons::DEBUG_ALT, "Run (Alt+3)"),
            (SideView::Designer, icons::PAINTCAN, "Designer: themes, icons, fonts, look (Alt+4)"),
        ];
        let active_fg = theme.c("activityBar.foreground");
        let inactive = theme.c("activityBar.inactiveForeground");
        let border = theme.c("activityBar.activeBorder");
        let errors: usize = self.problems.values().flatten().filter(|d| d.severity == Severity::Error).count();
        for (v, ic, tip) in views {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ACTIVITY_W, 48.0), Sense::click());
            let active = self.side == v && self.side_visible;
            let pill = Rect::from_center_size(rect.center(), Vec2::splat(36.0));
            if active {
                ui.painter().rect_filled(pill, CornerRadius::same(9), border.gamma_multiply(0.16));
                ui.painter().rect_filled(Rect::from_center_size(Pos2::new(rect.left() + 2.0, rect.center().y), Vec2::new(3.0, 18.0)), CornerRadius::same(2), border);
            } else if resp.hovered() {
                ui.painter().rect_filled(pill, CornerRadius::same(9), Color32::from_white_alpha(8));
            }
            let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
            let col = if active { active_fg } else { crate::workbench::mix(inactive, active_fg, hov) };
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, ic, icon_font(21.0), col);
            if v == SideView::Explorer && errors > 0 {
                let c = Pos2::new(rect.right() - 13.0, rect.bottom() - 14.0);
                ui.painter().circle_filled(c, 8.0, theme.c("activityBarBadge.background"));
                ui.painter().text(c, Align2::CENTER_CENTER, errors.min(99).to_string(), FontId::proportional(9.0), theme.c("activityBarBadge.foreground"));
            }
            if resp.on_hover_text(tip).clicked() {
                if active {
                    self.side_visible = false;
                } else {
                    self.side = v;
                    self.side_visible = true;
                    if v == SideView::Search {
                        self.search.focus = true;
                    }
                }
            }
        }
        // Tools: opens its own tab (Java & language tools)
        {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ACTIVITY_W, 48.0), Sense::click());
            let active = matches!(self.tabs.get(self.active).map(|t| &t.kind), Some(TabKind::Tools));
            let pill = Rect::from_center_size(rect.center(), Vec2::splat(36.0));
            if active {
                ui.painter().rect_filled(pill, CornerRadius::same(9), border.gamma_multiply(0.16));
            } else if resp.hovered() {
                ui.painter().rect_filled(pill, CornerRadius::same(9), Color32::from_white_alpha(8));
            }
            let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
            let col = if active { active_fg } else { crate::workbench::mix(inactive, active_fg, hov) };
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, icons::TOOLS, icon_font(21.0), col);
            let busy = self.tools_running();
            let no_java = crate::tools::find(&crate::tools::TOOLS[0], &self.settings.str("java.home")) == crate::tools::Found::Missing;
            if busy || no_java {
                let c = Pos2::new(rect.right() - 13.0, rect.bottom() - 14.0);
                ui.painter().circle_filled(c, 4.5, if busy { Color32::from_rgb(0xe8, 0xc0, 0x5a) } else { theme.c("activityBarBadge.background") });
            }
            let tip = if no_java { "Tools - Java is not installed yet" } else { "Tools: Java & language tools" };
            if resp.on_hover_text(tip).clicked() {
                self.pending_cmds.push("kav.openTools".into());
            }
        }
        // bottom: focus mode + settings gear
        let bottom = ui.max_rect().bottom();
        let frect = Rect::from_min_size(Pos2::new(ui.max_rect().left(), bottom - 96.0), Vec2::new(ACTIVITY_W, 48.0));
        let fresp = ui.interact(frect, Id::new("activity-focus"), Sense::click());
        let fh = ui.ctx().animate_bool(fresp.id, fresp.hovered());
        let fcol = if self.focus_mode { active_fg } else { crate::workbench::mix(inactive, active_fg, fh) };
        ui.painter().text(frect.center(), Align2::CENTER_CENTER, icons::EYE, icon_font(22.0), fcol);
        let fk = self.kb.label("workbench.action.toggleFocusMode").unwrap_or_default();
        if fresp.on_hover_text(format!("Focus Mode ({fk})")).clicked() {
            self.pending_cmds.push("workbench.action.toggleFocusMode".into());
        }
        let rect = Rect::from_min_size(Pos2::new(ui.max_rect().left(), bottom - 48.0), Vec2::new(ACTIVITY_W, 48.0));
        let resp = ui.interact(rect, Id::new("activity-gear"), Sense::click());
        let gh = ui.ctx().animate_bool(resp.id, resp.hovered());
        let col = crate::workbench::mix(inactive, active_fg, gh);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icons::SETTINGS_GEAR, icon_font(24.0), col);
        let popup_id = Id::new("gear-menu");
        if resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
        }
        egui::popup::popup_above_or_below_widget(ui, popup_id, &resp, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(240.0);
            self.menu_item(ui, "Command Palette...", "workbench.action.showCommands");
            ui.separator();
            self.menu_item(ui, "Settings", "workbench.action.openSettings");
            self.menu_item(ui, "Controls (Shortcuts)", "workbench.action.openKeybindingsEditor");
            ui.separator();
            self.menu_item(ui, "Themes", "workbench.action.selectTheme");
            self.menu_item(ui, "Designer", "workbench.view.designer");
            self.menu_item(ui, "Shortcut Cheatsheet", "workbench.action.showCheatsheet");
            self.menu_item(ui, "Create Theme From Current", "workbench.action.createThemeFromCurrent");
            ui.separator();
            self.menu_item(ui, "Terminal Mode (TUI)", "workbench.action.toggleTuiMode");
        });
    }

    // ================================================================ side bar
    fn side_header(&mut self, ui: &mut egui::Ui, theme: &Theme, title: &str) -> Rect {
        // calm, sentence-case header instead of VS Code's tiny CAPS
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::hover());
        let lower = title.to_lowercase();
        let mut c = lower.chars();
        let pretty = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        ui.painter().text(Pos2::new(rect.left() + 16.0, rect.center().y), Align2::LEFT_CENTER, pretty, FontId::proportional(12.0), theme.c("sideBarTitle.foreground"));
        rect
    }

    fn side_bar(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        match self.side {
            SideView::Explorer => self.explorer_view(ui, theme),
            SideView::Search => {
                let hr = self.side_header(ui, theme, "SEARCH");
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(hr.shrink2(Vec2::new(8.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
                if icon_button(&mut c, theme, icons::CLEAR_ALL, "Clear Search Results", 15.0).clicked() {
                    self.search.results.clear();
                    self.search.query.clear();
                    self.search.status.clear();
                }
                let root = self.workspace();
                let excl = self.settings.list("files.exclude");
                let acts = egui::Frame::new().inner_margin(Margin::symmetric(12, 0)).show(ui, |ui| self.search.ui(ui, theme, root.as_deref(), &excl)).inner;
                for a in acts {
                    match a {
                        search::Action::Open(p, line, cs, ce) => {
                            if let Some(i) = self.open_file(&p, true) {
                                if let Some(d) = self.tabs[i].doc_mut() {
                                    let a = d.char_of_line_col(line, cs);
                                    let b = d.char_of_line_col(line, ce);
                                    d.select(a, b, true);
                                }
                            }
                        }
                        search::Action::Replaced(paths) => {
                            for tab in self.tabs.iter_mut() {
                                if let Some(d) = tab.doc_mut() {
                                    if d.path.as_ref().map(|p| paths.contains(p)).unwrap_or(false) && !d.dirty {
                                        d.reload();
                                    }
                                }
                            }
                            self.toast(format!("Replaced in {} file(s).", paths.len()), Level::Info);
                        }
                    }
                }
            }
            SideView::Run => self.run_view(ui, theme),
            SideView::Designer => {
                self.side_header(ui, theme, "DESIGNER");
                self.designer_view(ui, theme);
            }
        }
    }

    fn explorer_view(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        self.side_header(ui, theme, "EXPLORER");
        let full = ui.available_rect_before_wrap();
        // ---- open editors
        let mut oc = self.explorer.open_editors_collapsed;
        section_header(ui, theme, "Open editors", &mut oc, |ui| {
            if icon_button(ui, theme, icons::CLOSE_ALL, "Close All Editors", 14.0).clicked() {
                self.pending_cmds.push("workbench.action.closeAllEditors".into());
            }
            if icon_button(ui, theme, icons::SAVE_ALL, "Save All", 14.0).clicked() {
                self.pending_cmds.push("workbench.action.files.saveAll".into());
            }
        });
        self.explorer.open_editors_collapsed = oc;
        if !oc {
            let mut activate = None;
            let mut close = None;
            for (i, t) in self.tabs.iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
                if i == self.active {
                    ui.painter().rect_filled(rect, 0.0, theme.c("list.inactiveSelectionBackground"));
                } else if resp.hovered() {
                    ui.painter().rect_filled(rect, 0.0, theme.c("list.hoverBackground"));
                }
                let dirty = t.doc().map(|d| d.dirty).unwrap_or(false);
                let x = rect.left() + 22.0;
                let cb = Rect::from_center_size(Pos2::new(x - 10.0, rect.center().y), Vec2::splat(16.0));
                let close_hover = ui.rect_contains_pointer(cb);
                if close_hover || (resp.hovered() && !dirty) {
                    ui.painter().text(cb.center(), Align2::CENTER_CENTER, icons::CLOSE, icon_font(14.0), theme.c("icon.foreground"));
                } else if dirty {
                    ui.painter().text(cb.center(), Align2::CENTER_CENTER, icons::CIRCLE_FILLED, icon_font(10.0), theme.c("icon.foreground"));
                }
                let (ic, col) = tab_icon(t);
                ui.painter().text(Pos2::new(x + 6.0, rect.center().y), Align2::LEFT_CENTER, ic, icon_font(15.0), col);
                let fg = theme.c("sideBar.foreground");
                let g = ui.painter().layout_no_wrap(t.title(), FontId::proportional(13.0), fg);
                let tw = g.size().x;
                ui.painter().galley(Pos2::new(x + 26.0, rect.center().y - g.size().y / 2.0), g, fg);
                if let Some(p) = t.path().and_then(|p| p.parent()) {
                    let rel = paths::relative(p, self.explorer.root_path());
                    ui.painter().text(Pos2::new(x + 32.0 + tw, rect.center().y), Align2::LEFT_CENTER, rel, FontId::proportional(11.5), theme.c("descriptionForeground"));
                }
                if resp.clicked() {
                    if close_hover {
                        close = Some(i);
                    } else {
                        activate = Some(i);
                    }
                }
                if resp.middle_clicked() {
                    close = Some(i);
                }
            }
            if let Some(i) = close {
                self.close_tab(i, false);
            } else if let Some(i) = activate {
                self.set_active(i);
            }
        }

        // ---- folder
        let outline_h = if self.explorer.outline_collapsed { 22.0 } else { (full.height() * 0.3).clamp(120.0, 320.0) };
        match self.workspace() {
            None => {
                let mut c = false;
                section_header(ui, theme, "No folder opened", &mut c, |_| {});
                egui::Frame::new().inner_margin(Margin::symmetric(20, 12)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.label(RichText::new("You have not yet opened a folder.").color(theme.c("sideBar.foreground")));
                    let w = ui.available_width();
                    if primary_button(ui, theme, "Open Folder", w).clicked() {
                        self.pending_cmds.push("workbench.action.files.openFolder".into());
                    }
                    if primary_button(ui, theme, "New Project", w).clicked() {
                        self.pending_cmds.push("project.new".into());
                    }
                    if primary_button(ui, theme, "Open Project", w).clicked() {
                        self.pending_cmds.push("project.open".into());
                    }
                    if !self.recent_folders.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new("Recent").color(theme.c("descriptionForeground")));
                        for f in self.recent_folders.clone().iter().take(6) {
                            let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| f.display().to_string());
                            if ui.link(RichText::new(name).color(theme.c("textLink.foreground"))).on_hover_text(f.display().to_string()).clicked() {
                                self.open_folder(f);
                            }
                        }
                    }
                });
            }
            Some(root) => {
                let name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let mut rc = self.explorer.collapsed_root;
                section_header(ui, theme, &name, &mut rc, |ui| {
                    if icon_button(ui, theme, icons::COLLAPSE_ALL, "Collapse Folders in Explorer", 14.0).clicked() {
                        self.explorer.collapse_all();
                    }
                    if icon_button(ui, theme, icons::REFRESH, "Refresh Explorer", 14.0).clicked() {
                        self.explorer.refresh();
                    }
                    if icon_button(ui, theme, icons::NEW_FOLDER, "New Folder...", 14.0).clicked() {
                        self.explorer.start_new(EditKind::NewFolder);
                    }
                    if icon_button(ui, theme, icons::NEW_FILE, "New File...", 14.0).clicked() {
                        self.explorer.start_new(EditKind::NewFile);
                    }
                    if icon_button(ui, theme, icons::COFFEE, "New Java Class...", 14.0).clicked() {
                        self.pending_cmds.push("java.newClass".into());
                    }
                });
                self.explorer.collapsed_root = rc;
                if !rc {
                    let h = (ui.available_height() - outline_h).max(60.0);
                    let open: Vec<PathBuf> = self.tabs.iter().filter_map(|t| t.path().map(Path::to_path_buf)).collect();
                    let dirty: Vec<PathBuf> = self.tabs.iter().filter_map(|t| t.doc().filter(|d| d.dirty).and_then(|d| d.path.clone())).collect();
                    let active = self.active_doc().and_then(|d| d.path.clone());
                    let indent = self.settings.int("workbench.tree.indent") as f32;
                    let guides = self.settings.bool("workbench.tree.renderIndentGuides");
                    let mut acts = Vec::new();
                    self.explorer.clip_ready = self.file_clip.is_some();
                    self.explorer.cut = match &self.file_clip {
                        Some((p, true)) => p.clone(),
                        _ => Vec::new(),
                    };
                    if self.term_focus {
                        self.explorer.focused = false;
                    }
                    ui.allocate_ui(Vec2::new(ui.available_width(), h), |ui| {
                        egui::ScrollArea::vertical().id_salt("explorer-tree").auto_shrink([false, false]).show(ui, |ui| {
                            acts = self.explorer.ui(ui, theme, indent, guides, &open, active.as_deref(), &dirty);
                            // click on empty space: deselect / context menu
                            let rest = ui.available_rect_before_wrap();
                            if rest.height() > 0.0 {
                                let r = ui.interact(rest, Id::new("explorer-empty"), Sense::click());
                                if r.clicked() {
                                    self.explorer.selected = None;
                                }
                                r.context_menu(|ui| {
                                    if ui.button("New File...").clicked() {
                                        self.explorer.selected = None;
                                        self.explorer.start_new(EditKind::NewFile);
                                        ui.close_menu();
                                    }
                                    if ui.button("New Folder...").clicked() {
                                        self.explorer.selected = None;
                                        self.explorer.start_new(EditKind::NewFolder);
                                        ui.close_menu();
                                    }
                                    if ui.button("New Java Class...").clicked() {
                                        self.explorer.selected = None;
                                        self.pending_cmds.push("java.newClass".into());
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if ui.button("Open in Integrated Terminal").clicked() {
                                        let ws = self.workspace();
                                        self.new_terminal(ws);
                                        ui.close_menu();
                                    }
                                    if ui.button("Reveal in File Explorer").clicked() {
                                        if let Some(w) = self.workspace() {
                                            self.reveal_in_os(&w);
                                        }
                                        ui.close_menu();
                                    }
                                });
                            }
                        });
                    });
                    self.handle_explorer_actions(ui.ctx(), acts);
                }
            }
        }
        // ---- outline (pinned to the bottom)
        let rest = ui.available_rect_before_wrap();
        if rest.height() > outline_h {
            ui.add_space(rest.height() - outline_h);
        }
        let mut ol = self.explorer.outline_collapsed;
        section_header(ui, theme, "Outline", &mut ol, |_| {});
        self.explorer.outline_collapsed = ol;
        if !ol {
            self.outline(ui, theme);
        }
    }

    fn outline(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let a = self.active;
        let Some(d) = self.tabs.get_mut(a).and_then(|t| t.doc_mut()) else {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.label(RichText::new("No editor is active.").color(theme.c("descriptionForeground")));
            });
            return;
        };
        if d.lang.id != "java" {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.label(RichText::new("The active editor cannot provide outline information.").color(theme.c("descriptionForeground")));
            });
            return;
        }
        if d.outline.as_ref().map(|(r, _)| *r != d.rev).unwrap_or(true) {
            d.outline = Some((d.rev, crate::java::parse_source(&d.text)));
        }
        let cursor = d.sel.1;
        let syms = d.outline.as_ref().unwrap().1.symbols.clone();
        let mut goto = None;
        egui::ScrollArea::vertical().id_salt("outline").auto_shrink([false, false]).show(ui, |ui| {
            let cur = syms.iter().rposition(|s| s.start <= cursor && cursor <= s.end);
            for (i, s) in syms.iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
                if Some(i) == cur {
                    ui.painter().rect_filled(rect, 0.0, theme.c("list.inactiveSelectionBackground"));
                } else if resp.hovered() {
                    ui.painter().rect_filled(rect, 0.0, theme.c("list.hoverBackground"));
                }
                let x = rect.left() + 20.0 + s.depth as f32 * 12.0;
                ui.painter().text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, symbol_icon(s.kind), icon_font(15.0), symbol_color(s.kind));
                let g = ui.painter().layout_no_wrap(s.name.clone(), FontId::proportional(13.0), theme.c("sideBar.foreground"));
                let w = g.size().x;
                ui.painter().galley(Pos2::new(x + 20.0, rect.center().y - g.size().y / 2.0), g, Color32::WHITE);
                ui.painter().text(Pos2::new(x + 26.0 + w, rect.center().y), Align2::LEFT_CENTER, &s.detail, FontId::proportional(11.5), theme.c("descriptionForeground"));
                if resp.clicked() {
                    goto = Some(s.start);
                }
            }
        });
        if let Some(p) = goto {
            if let Some(d) = self.active_doc_mut() {
                d.select(p, p, true);
            }
        }
    }

    fn handle_explorer_actions(&mut self, ctx: &egui::Context, acts: Vec<explorer::Action>) {
        for a in acts {
            match a {
                explorer::Action::Open(p) => {
                    self.open_file(&p, false);
                }
                explorer::Action::OpenPreview(p) => {
                    self.open_file(&p, true);
                }
                explorer::Action::Created(p, is_dir) => {
                    if !is_dir {
                        if p.extension().map(|e| e == "java").unwrap_or(false) && std::fs::metadata(&p).map(|m| m.len() == 0).unwrap_or(false) {
                            // fill an empty .java file with a class skeleton
                            let name = p.file_stem().unwrap().to_string_lossy().to_string();
                            let dir = p.parent().unwrap().to_path_buf();
                            let _ = std::fs::remove_file(&p);
                            self.create_java_class(&dir, &name);
                        } else {
                            self.open_file(&p, false);
                        }
                    }
                }
                explorer::Action::Rename(from, to) => match self.rename_path(&from, &to) {
                    Ok(_) => {
                        self.explorer.undo_moves.push((from.clone(), to.clone()));
                        self.explorer.selected = Some(to);
                        self.save_session();
                    }
                    Err(e) => self.toast(e, Level::Error),
                },
                explorer::Action::Renamed(from, to) => {
                    self.explorer.undo_moves.push((from.clone(), to.clone()));
                    self.on_path_renamed(&from, &to);
                }
                explorer::Action::Move(src, dir) => self.move_into(&src, &dir),
                explorer::Action::Import(files, dir) => self.import_files(&files, &dir),
                explorer::Action::UndoMove => {
                    if let Some((from, to)) = self.explorer.undo_moves.pop() {
                        let name = from.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        if from.exists() {
                            self.toast(format!("Cannot undo: '{name}' exists again at its old place."), Level::Warn);
                        } else {
                            match crate::fileops::move_path(&to, &from) {
                                Ok(_) => {
                                    self.on_path_renamed(&to, &from);
                                    self.explorer.refresh();
                                    self.explorer.reveal(&from);
                                    self.toast(format!("Undone: '{name}' is back."), Level::Info);
                                }
                                Err(e) => self.toast(format!("Could not undo: {e}"), Level::Error),
                            }
                        }
                    }
                }
                explorer::Action::Clip(paths, cut) => self.clip_files(paths, cut),
                explorer::Action::Paste(target) => {
                    let _ = self.paste_files(&target);
                }
                explorer::Action::Duplicate(p) => {
                    let _ = self.duplicate_path(&p);
                }
                explorer::Action::Delete(p) => {
                    if self.settings.bool("explorer.confirmDelete") {
                        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        self.modal = Some(Modal {
                            kind: ModalKind::Delete(p.clone()),
                            title: "Delete".into(),
                            message: format!("Are you sure you want to delete '{name}'{}?\n\nYou can restore it from the Recycle Bin.", if p.is_dir() { " and its contents" } else { "" }),
                            input: None,
                            focus: true,
                            choice: String::new(),
                        });
                    } else {
                        let _ = self.delete_path(&p);
                    }
                }
                explorer::Action::RevealInOs(p) => self.reveal_in_os(&p),
                explorer::Action::OpenTerminal(p) => {
                    let dir = if p.is_dir() { p } else { p.parent().map(Path::to_path_buf).unwrap_or(p) };
                    self.new_terminal(Some(dir));
                }
                explorer::Action::CopyPath(p) => ctx.copy_text(p.display().to_string()),
                explorer::Action::CopyRelPath(p) => ctx.copy_text(paths::relative(&p, self.explorer.root_path())),
                explorer::Action::NewJavaClass(dir) => self.ask_new_class(dir),
                explorer::Action::Run(p) => {
                    if self.open_file(&p, false).is_some() {
                        self.run();
                    }
                }
                explorer::Action::Error(e) => self.toast(e, Level::Error),
            }
        }
    }

    fn run_view(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        self.side_header(ui, theme, "RUN");
        egui::Frame::new().inner_margin(Margin::symmetric(16, 8)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let w = ui.available_width();
            let running = self.program_running();
            if primary_button(ui, theme, &format!("{}  Run{}", icons::PLAY, self.kb.label("java.run").map(|k| format!("  ({k})")).unwrap_or_default()), w).clicked() {
                self.pending_cmds.push("java.run".into());
            }
            if secondary_button(ui, theme, &format!("{}  Build Workspace", icons::PACKAGE), w).clicked() {
                self.pending_cmds.push("java.build".into());
            }
            if running && secondary_button(ui, theme, &format!("{}  Stop", icons::DEBUG_STOP), w).clicked() {
                self.pending_cmds.push("java.stop".into());
            }
            ui.add_space(6.0);
            let desc = theme.c("descriptionForeground");
            let mains: Vec<String> = {
                let mut v: Vec<String> = self.project.values().filter_map(|s| s.has_main.clone()).collect();
                v.sort();
                v
            };
            if self.workspace().is_some() {
                ui.label(RichText::new("MAIN CLASSES").size(11.0).color(desc));
                if mains.is_empty() {
                    ui.label(RichText::new("No class with a main method found.").color(desc));
                }
                for m in mains {
                    let r = ui.add(egui::Button::new(RichText::new(format!("{}  {}", icons::PLAY, m)).color(theme.c("sideBar.foreground"))).frame(false));
                    if r.on_hover_text("Build and run this class").clicked() {
                        self.build(BuildThen::Run(Some(m.clone())));
                    }
                }
                ui.add_space(8.0);
                if let Some(ws) = self.workspace() {
                    let lay = crate::java::layout(&ws, &self.settings);
                    ui.label(RichText::new("PROJECT LAYOUT").size(11.0).color(desc));
                    let rel = |p: &Path| paths::relative(p, Some(&ws));
                    let roots: Vec<String> = lay.src_roots.iter().map(|p| rel(p)).collect();
                    ui.label(RichText::new(format!("Sources: {}", if roots.is_empty() { "(none found)".into() } else { roots.join(", ") })).color(desc).size(12.0));
                    ui.label(RichText::new(format!("Output: {}", rel(&lay.out))).color(desc).size(12.0));
                    ui.label(RichText::new(format!("Classpath entries: {}", lay.classpath.len())).color(desc).size(12.0));
                    if ui.link(RichText::new("Configure in Settings › Java").color(theme.c("textLink.foreground"))).clicked() {
                        self.open_settings_ui();
                        self.settings_ui.query = "java".into();
                    }
                }
            } else {
                ui.label(RichText::new("Open a folder to build and run Java projects. Single files can be run directly (F5).").color(desc));
            }
            ui.add_space(8.0);
            ui.label(RichText::new("JDK").size(11.0).color(desc));
            let jdk = paths::jdk_home(&self.settings.str("java.home"));
            ui.label(
                RichText::new(match (&jdk, &self.jdk_version) {
                    (Some(p), Some(v)) => format!("Java {v}\n{}", p.display()),
                    (Some(p), None) => format!("starting...\n{}", p.display()),
                    _ => "No JDK found. Put a JDK into the 'jdk' folder or set java.home.".into(),
                })
                .color(desc)
                .size(12.0),
            );
        });
    }

    // ================================================================ status bar
    fn status_bar(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let fg = theme.c("statusBar.foreground");
        let hover = theme.c("statusBarItem.hoverBackground");
        let rect = ui.max_rect();
        let item = |ui: &mut egui::Ui, text: &str, tip: &str| -> egui::Response {
            let g = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(12.0), fg);
            let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 16.0, STATUS_H), Sense::click());
            let hv = ui.ctx().animate_bool(resp.id, resp.hovered());
            if hv > 0.0 {
                ui.painter().rect_filled(r, 0.0, hover.gamma_multiply(hv));
            }
            ui.painter().galley(Pos2::new(r.left() + 8.0, r.center().y - g.size().y / 2.0), g, fg);
            if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
        };
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            // remote-ish badge
            let (r, resp) = ui.allocate_exact_size(Vec2::new(34.0, STATUS_H), Sense::click());
            ui.painter().rect_filled(r, 0.0, theme.c("statusBarItem.remoteBackground"));
            ui.painter().text(r.center(), Align2::CENTER_CENTER, icons::COFFEE, icon_font(14.0), theme.c("statusBarItem.remoteForeground"));
            if resp.on_hover_text("Kav IDE - Show All Commands").clicked() {
                self.pending_cmds.push("workbench.action.showCommands".into());
            }
            let errors: usize = self.problems.values().flatten().filter(|d| d.severity == Severity::Error).count();
            let warns: usize = self.problems.values().flatten().filter(|d| d.severity != Severity::Error).count();
            if item(ui, &format!("{} {}  {} {}", icons::ERROR, errors, icons::WARNING, warns), "Problems").clicked() {
                self.pending_cmds.push("workbench.actions.view.problems".into());
            }
            if let Some(s) = self.status_extra.clone() {
                item(ui, &s, "");
            }
            let running = self.program_running();
            if running {
                if item(ui, &format!("{} Stop", icons::DEBUG_STOP), "Stop the running program (Alt+X)").clicked() {
                    self.pending_cmds.push("java.stop".into());
                }
            } else if self.active_doc().is_some() || self.workspace().is_some() {
                if item(ui, &format!("{} Run", icons::PLAY), "Run (F5)").clicked() {
                    self.pending_cmds.push("java.run".into());
                }
            }
            if let Some(p) = self.kb.pending_label.clone() {
                item(ui, &p, "");
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                item(ui, icons::BELL, "No new notifications");
                let jdk = self.jdk_version.clone().map(|v| format!("{} Java {v}", icons::COFFEE)).unwrap_or_else(|| format!("{} Java", icons::COFFEE));
                if item(ui, &jdk, "JDK info").clicked() {
                    self.pending_cmds.push("java.showJdk".into());
                }
                let es = self.editor_settings();
                let a = self.active;
                if let Some(d) = self.tabs.get(a).and_then(|t| t.doc()) {
                    if item(ui, d.lang.name, "Select Language Mode").clicked() {
                        self.pending_cmds.push("editor.action.changeLanguageMode".into());
                    }
                    let eol = d.eol_label();
                    if item(ui, eol, "Select End of Line Sequence").clicked() {
                        if let Some(d) = self.active_doc_mut() {
                            d.crlf = !d.crlf;
                            d.dirty = true;
                        }
                    }
                    item(ui, "UTF-8", "Encoding");
                    let ind = if es.insert_spaces { format!("Spaces: {}", es.tab_size) } else { format!("Tab Size: {}", es.tab_size) };
                    if item(ui, &ind, "Indentation (change in Settings)").clicked() {
                        self.open_settings_ui();
                        self.settings_ui.query = "editor.tabSize".into();
                    }
                    let d = self.tabs.get(a).and_then(|t| t.doc()).unwrap();
                    let (l, c) = d.line_col(d.sel.1);
                    let n = (d.sel.0 as isize - d.sel.1 as isize).unsigned_abs();
                    let txt = if n > 0 { format!("Ln {}, Col {} ({} selected)", l + 1, c + 1, n) } else { format!("Ln {}, Col {}", l + 1, c + 1) };
                    if item(ui, &txt, "Go to Line/Column").clicked() {
                        self.pending_cmds.push("workbench.action.gotoLine".into());
                    }
                }
            });
        });
    }

    // ================================================================ editor area
    fn editor_area(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        if self.tabs.is_empty() {
            self.empty_editor(ui, theme);
            return;
        }
        let focus = self.focus_mode;
        let hide_tabs = focus && self.settings.bool("workbench.focusMode.hideTabs");
        if !hide_tabs {
            self.tab_bar(ui, theme);
        }
        if self.tabs.is_empty() {
            return;
        }
        self.active = self.active.min(self.tabs.len() - 1);
        let a = self.active;
        match &self.tabs[a].kind {
            TabKind::Welcome => self.welcome(ui, theme),
            TabKind::Tools => self.tools_page(ui, theme),
            TabKind::Settings => {
                let names = self.theme_names();
                let acts = egui::Frame::new().inner_margin(Margin::symmetric(0, 0)).show(ui, |ui| settings_ui::show(ui, &mut self.settings_ui, &mut self.settings, theme, &names)).inner;
                for a in acts {
                    match a {
                        settings_ui::Action::OpenJson => self.pending_cmds.push("workbench.action.openSettingsJson".into()),
                        settings_ui::Action::OpenKeybindings => self.pending_cmds.push("workbench.action.openGlobalKeybindings".into()),
                        settings_ui::Action::OpenThemesFolder => self.pending_cmds.push("workbench.action.openThemesFolder".into()),
                        settings_ui::Action::Changed(k) => {
                            if let Some(e) = self.settings.error.clone() {
                                self.toast(e, Level::Error);
                            }
                            if k.starts_with("java.home") {
                                self.java.stop();
                                self.jdk_version = None;
                                self.java.start(&self.settings.str("java.home"), ui.ctx().clone());
                            }
                            // keep an open settings.json in sync
                            let sf = paths::settings_file();
                            for t in self.tabs.iter_mut() {
                                if let Some(d) = t.doc_mut() {
                                    if d.path.as_deref() == Some(sf.as_path()) && !d.dirty {
                                        d.reload();
                                    }
                                }
                            }
                        }
                    }
                }
                self.editor_focused = false;
            }
            TabKind::Doc(_) => {
                if self.settings.bool("workbench.editor.breadcrumbs") && !hide_tabs {
                    self.breadcrumbs(ui, theme);
                }
                let mut es = self.editor_settings();
                if focus {
                    es.minimap = false;
                }
                // focus mode: the editor stretches over the whole window; line numbers stay at the
                // left edge, "center the code" only indents the text column
                let full_w = ui.available_width();
                let max_w = self.settings.int("workbench.focusMode.maxWidth").max(300) as f32;
                if focus && self.settings.bool("workbench.focusMode.centerLayout") && full_w > max_w + 80.0 {
                    es.pad_left = ((full_w - max_w) / 2.0 - 40.0).max(0.0);
                }
                let cmds: Vec<String> = self.editor_cmds.drain(..).collect();
                let jdk = self.jdk_index.clone();
                let style_key = self.style_key;
                let project = std::mem::take(&mut self.project_classes);
                let t = ui.input(|i| i.time);
                let out = {
                    let doc = self.tabs[a].doc_mut().unwrap();
                    let mut env = Env { theme, style_key, s: &es, jdk: jdk.as_deref(), project: &project, commands: cmds };
                    let o = editor::show(ui, doc, &mut env);
                    if o.changed {
                        doc.mark_changed(t);
                        doc.preview = false;
                    }
                    o
                };
                self.project_classes = project;
                if out.focused && !self.term_focus {
                    self.editor_focused = true;
                } else if ui.input(|i| i.pointer.any_pressed()) {
                    self.editor_focused = false;
                }
                if let Some((w, _)) = out.goto_definition {
                    self.goto_definition(&w);
                }
            }
        }
    }

    fn breadcrumbs(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let a = self.active;
        let Some(d) = self.tabs.get(a).and_then(|t| t.doc()) else { return };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, theme.c("breadcrumb.background"));
        let fg = theme.c("breadcrumb.foreground");
        let mut parts: Vec<String> = Vec::new();
        if let Some(p) = &d.path {
            let rel = paths::relative(p, self.explorer.root_path());
            parts.extend(rel.split(['\\', '/']).filter(|s| !s.is_empty()).map(String::from));
        } else {
            parts.push(d.title());
        }
        let mut x = rect.left() + 16.0;
        let n = parts.len();
        for (i, p) in parts.iter().enumerate() {
            if i == n - 1 {
                let (ic, col) = icons::file_icon(p);
                ui.painter().text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, ic, icon_font(14.0), col);
                x += 18.0;
            }
            let g = ui.painter().layout_no_wrap(p.clone(), FontId::proportional(12.5), fg);
            let w = g.size().x;
            ui.painter().galley(Pos2::new(x, rect.center().y - g.size().y / 2.0), g, fg);
            x += w + 4.0;
            if i < n - 1 {
                ui.painter().text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, icons::CHEVRON_RIGHT, icon_font(13.0), fg);
                x += 18.0;
            }
        }
        // current symbol (Java)
        if d.lang.id == "java" {
            if let Some((_, info)) = &d.outline {
                let cur = d.sel.1;
                let chain: Vec<&crate::java::Symbol> = info.symbols.iter().filter(|s| s.start <= cur && cur <= s.end).collect();
                for s in chain {
                    ui.painter().text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, icons::CHEVRON_RIGHT, icon_font(13.0), fg);
                    x += 18.0;
                    ui.painter().text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, symbol_icon(s.kind), icon_font(14.0), symbol_color(s.kind));
                    x += 18.0;
                    let g = ui.painter().layout_no_wrap(s.name.clone(), FontId::proportional(12.5), fg);
                    let w = g.size().x;
                    ui.painter().galley(Pos2::new(x, rect.center().y - g.size().y / 2.0), g, fg);
                    x += w + 4.0;
                }
            } else if let Some(d) = self.tabs.get_mut(a).and_then(|t| t.doc_mut()) {
                d.outline = Some((d.rev, crate::java::parse_source(&d.text)));
            }
        }
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), TABS_H), Sense::hover());
        ui.painter().rect_filled(bar, 0.0, theme.c("editor.background"));
        let mut activate = None;
        let mut close = None;
        let mut ctx_action: Option<(usize, &'static str)> = None;
        let show_icons = self.settings.bool("workbench.editor.showIcons");
        let run_rect_w = 70.0;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(bar.min, Pos2::new(bar.right() - run_rect_w, bar.bottom()))));
        egui::ScrollArea::horizontal().id_salt("tabs").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut child, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (i, t) in self.tabs.iter().enumerate() {
                    let active = i == self.active;
                    let dirty = t.doc().map(|d| d.dirty).unwrap_or(false);
                    let preview = t.doc().map(|d| d.preview).unwrap_or(false);
                    let has_err = t.doc().map(|d| d.diags.iter().any(|x| x.severity == Severity::Error)).unwrap_or(false);
                    let title = t.title();
                    let font = if preview { FontId::new(13.0, FontFamily::Proportional) } else { FontId::proportional(13.0) };
                    let fg = if has_err {
                        theme.c("list.errorForeground")
                    } else if active {
                        theme.c("tab.activeForeground")
                    } else {
                        theme.c("tab.inactiveForeground")
                    };
                    let mut job = egui::text::LayoutJob::simple_singleline(title.clone(), font, fg);
                    if preview {
                        job.sections[0].format.italics = true;
                    }
                    let g = ui.fonts(|f| f.layout_job(job));
                    let w = g.size().x + if show_icons { 26.0 } else { 0.0 } + 52.0;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w.max(80.0), TABS_H), Sense::click_and_drag());
                    let th = ui.ctx().animate_bool(resp.id, resp.hovered());
                    let chip = Rect::from_min_max(Pos2::new(rect.left() + 3.0, rect.top() + 5.0), Pos2::new(rect.right() - 1.0, rect.bottom() - 3.0));
                    let ebg = theme.c("editor.background");
                    if active {
                        ui.painter().rect_filled(chip, CornerRadius::same(7), crate::workbench::shade(ebg, 0.07));
                        ui.painter().rect_filled(Rect::from_center_size(Pos2::new(chip.center().x, chip.bottom() - 1.5), Vec2::new((chip.width() - 28.0).max(10.0), 2.0)), CornerRadius::same(1), theme.c("tab.activeBorderTop"));
                    } else if th > 0.0 {
                        ui.painter().rect_filled(chip, CornerRadius::same(7), crate::workbench::shade(ebg, 0.04 * th));
                    }
                    let mut x = rect.left() + 12.0;
                    if show_icons {
                        let (ic, col) = tab_icon(t);
                        ui.painter().text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, ic, icon_font(15.0), col);
                        x += 22.0;
                    }
                    ui.painter().galley(Pos2::new(x, rect.center().y - g.size().y / 2.0), g, fg);
                    let cb = Rect::from_center_size(Pos2::new(rect.right() - 16.0, rect.center().y), Vec2::splat(20.0));
                    let over_close = ui.rect_contains_pointer(cb);
                    if over_close {
                        ui.painter().rect_filled(cb, CornerRadius::same(4), theme.c("toolbar.hoverBackground"));
                    }
                    if over_close || ((active || resp.hovered()) && !dirty) {
                        ui.painter().text(cb.center(), Align2::CENTER_CENTER, icons::CLOSE, icon_font(14.0), fg);
                    } else if dirty {
                        ui.painter().text(cb.center(), Align2::CENTER_CENTER, icons::CIRCLE_FILLED, icon_font(10.0), fg);
                    }
                    let tip = t.path().map(|p| p.display().to_string()).unwrap_or(title);
                    let resp = resp.on_hover_text(tip);
                    if resp.clicked() {
                        if over_close {
                            close = Some(i);
                        } else {
                            activate = Some(i);
                        }
                    }
                    if resp.double_clicked() {
                        ctx_action = Some((i, "keep"));
                    }
                    if resp.middle_clicked() {
                        close = Some(i);
                    }
                    resp.context_menu(|ui| {
                        for (l, a) in [("Close", "close"), ("Close Others", "others"), ("Close to the Right", "right"), ("Close Saved", "saved"), ("Close All", "all")] {
                            if ui.button(l).clicked() {
                                ctx_action = Some((i, a));
                                ui.close_menu();
                            }
                        }
                        if t.path().is_some() {
                            ui.separator();
                            for (l, a) in [("Copy Path", "copy"), ("Copy Relative Path", "copyrel"), ("Reveal in Explorer View", "reveal"), ("Reveal in File Explorer", "os")] {
                                if ui.button(l).clicked() {
                                    ctx_action = Some((i, a));
                                    ui.close_menu();
                                }
                            }
                        }
                        if preview {
                            ui.separator();
                            if ui.button("Keep Open").clicked() {
                                ctx_action = Some((i, "keep"));
                                ui.close_menu();
                            }
                        }
                    });
                }
            });
        });
        // run button on the right of the tab bar (like VS Code's editor actions)
        let mut rc = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(Pos2::new(bar.right() - run_rect_w, bar.top()), bar.max)).layout(Layout::right_to_left(Align::Center)));
        rc.spacing_mut().item_spacing.x = 0.0;
        rc.add_space(6.0);
        if icon_button(&mut rc, theme, icons::ELLIPSIS, "More Actions...", 15.0).clicked() {
            self.pending_cmds.push("workbench.action.showCommands".into());
        }
        let is_doc = self.active_doc().is_some();
        if is_doc && icon_button(&mut rc, theme, icons::PLAY, "Run (F5)", 16.0).clicked() {
            self.pending_cmds.push("java.run".into());
        }

        if let Some(i) = close {
            self.close_tab(i, false);
        } else if let Some(i) = activate {
            self.set_active(i);
        }
        if let Some((i, a)) = ctx_action {
            let id = self.tabs.get(i).map(|t| t.id).unwrap_or(0);
            let path = self.tabs.get(i).and_then(|t| t.path()).map(Path::to_path_buf);
            match a {
                "close" => self.close_tab(i, false),
                "others" => {
                    let ids: Vec<u64> = self.tabs.iter().filter(|t| t.id != id && !t.doc().map(|d| d.dirty).unwrap_or(false)).map(|t| t.id).collect();
                    for x in ids {
                        self.close_tab_id(x, true);
                    }
                    self.active = self.tabs.iter().position(|t| t.id == id).unwrap_or(0);
                }
                "right" => {
                    let ids: Vec<u64> = self.tabs.iter().skip(i + 1).filter(|t| !t.doc().map(|d| d.dirty).unwrap_or(false)).map(|t| t.id).collect();
                    for x in ids {
                        self.close_tab_id(x, true);
                    }
                }
                "saved" => {
                    let ids: Vec<u64> = self.tabs.iter().filter(|t| !t.doc().map(|d| d.dirty).unwrap_or(false)).map(|t| t.id).collect();
                    for x in ids {
                        self.close_tab_id(x, true);
                    }
                }
                "all" => self.pending_cmds.push("workbench.action.closeAllEditors".into()),
                "copy" => {
                    if let Some(p) = path {
                        ui.ctx().copy_text(p.display().to_string());
                    }
                }
                "copyrel" => {
                    if let Some(p) = path {
                        ui.ctx().copy_text(paths::relative(&p, self.explorer.root_path()));
                    }
                }
                "reveal" => {
                    if let Some(p) = path {
                        self.explorer.reveal(&p);
                        self.side = SideView::Explorer;
                        self.side_visible = true;
                    }
                }
                "os" => {
                    if let Some(p) = path {
                        self.reveal_in_os(&p);
                    }
                }
                "keep" => {
                    if let Some(d) = self.tabs.get_mut(i).and_then(|t| t.doc_mut()) {
                        d.preview = false;
                    }
                }
                _ => {}
            }
        }
    }

    fn empty_editor(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let rect = ui.max_rect();
        let c = rect.center();
        let wm = theme.c("editorWatermark.foreground");
        let logo = (rect.height() * 0.28).clamp(80.0, 250.0);
        ui.painter().text(Pos2::new(c.x, c.y - logo * 0.35), Align2::CENTER_CENTER, icons::COFFEE, icon_font(logo), wm.gamma_multiply(0.18));
        let rows = [
            (icons::LIST_FLAT, "Show All Commands", "workbench.action.showCommands"),
            (icons::GO_TO_FILE, "Go to File", "workbench.action.quickOpen"),
            (icons::NEW_FILE, "New File", "workbench.action.files.newUntitledFile"),
            (icons::FOLDER_OPENED, "Open Folder", "workbench.action.files.openFolder"),
            (icons::KEYBOARD, "Shortcuts", "workbench.action.showCheatsheet"),
            (icons::TERMINAL, "Terminal Mode (TUI)", "workbench.action.toggleTuiMode"),
        ];
        let w = 310.0;
        let left = c.x - w / 2.0;
        let mut y = c.y + logo * 0.35 + 30.0;
        let font = FontId::proportional(13.0);
        let kfont = FontId::proportional(11.0);
        for (ic, label, cmd) in rows {
            let row = Rect::from_min_size(Pos2::new(left - 6.0, y - 13.0), Vec2::new(w + 12.0, 26.0));
            let resp = ui.interact(row, Id::new(("empty-row", cmd)), Sense::click());
            let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
            if hov > 0.0 {
                ui.painter().rect_filled(row, CornerRadius::same(5), theme.c("list.hoverBackground").gamma_multiply(hov * 0.6));
            }
            let fg = crate::workbench::mix(wm, theme.c("foreground"), hov);
            ui.painter().text(Pos2::new(left + 8.0, y), Align2::CENTER_CENTER, ic, icon_font(14.0), fg);
            ui.painter().text(Pos2::new(left + 24.0, y), Align2::LEFT_CENTER, label, font.clone(), fg);
            // key caps, right aligned: [Alt] + [P]
            if let Some(key) = self.kb.label(cmd) {
                let first = key.split(' ').next().unwrap_or("").to_string();
                let parts: Vec<&str> = first.split('+').filter(|p| !p.is_empty()).collect();
                let mut x = left + w;
                for (i, p) in parts.iter().enumerate().rev() {
                    let g = ui.painter().layout_no_wrap(p.to_string(), kfont.clone(), fg);
                    let kw = g.size().x.max(8.0) + 10.0;
                    let kr = Rect::from_min_size(Pos2::new(x - kw, y - 9.0), Vec2::new(kw, 18.0));
                    ui.painter().rect_filled(kr, CornerRadius::same(3), theme.c("keybindingLabel.background"));
                    ui.painter().rect_stroke(kr, CornerRadius::same(3), Stroke::new(1.0, theme.c("widget.border").gamma_multiply(0.7)), egui::StrokeKind::Inside);
                    ui.painter().galley(Pos2::new(kr.center().x - g.size().x / 2.0, kr.center().y - g.size().y / 2.0), g, fg);
                    x = kr.left();
                    if i > 0 {
                        ui.painter().text(Pos2::new(x - 7.0, y), Align2::CENTER_CENTER, "+", kfont.clone(), wm);
                        x -= 14.0;
                    }
                }
            }
            if resp.clicked() {
                self.pending_cmds.push(cmd.into());
            }
            y += 28.0;
        }
        // double click on empty area = new file
        let r = ui.interact(rect, Id::new("empty-editor"), Sense::click());
        if r.double_clicked() {
            self.new_untitled();
        }
    }

    // ================================================================ tools tab
    fn tools_page(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        use crate::tools::{Found, Live, TOOLS};
        let fg = theme.c("foreground");
        let dim = theme.c("descriptionForeground");
        let ok = Color32::from_rgb(0x89, 0xd1, 0x85);
        let warn = Color32::from_rgb(0xe8, 0xc0, 0x5a);
        let bad = theme.c("errorForeground");
        let sys = theme.c("textLink.foreground");
        let line = theme.c("welcomePage.tileBorder");
        let hover_bg = theme.c("list.hoverBackground");
        let status = self.tools_ui.status(&self.settings.str("java.home"));
        let running = self.tools_running();
        if running {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
        }
        let mut install: Option<(Vec<String>, bool)> = None;
        let mut remove: Option<&'static str> = None;
        // look for updates once per session, when the tab is first shown
        if !self.tools_ui.checked && !self.tools_ui.checking() && status.iter().any(|f| matches!(f, Found::Portable(_))) {
            self.tools_ui.start_check(ui.ctx());
        }
        let checking = self.tools_ui.checking();
        let updates = self.tools_ui.updates();
        egui::ScrollArea::vertical().id_salt("tools-page").auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width();
            let cw = (w - 80.0).clamp(420.0, 820.0);
            let margin = ((w - cw) / 2.0).max(20.0);
            egui::Frame::new().inner_margin(Margin { left: margin as i8, right: 0, top: 36, bottom: 30 }).show(ui, |ui| {
                ui.set_width(cw);
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icons::TOOLS).font(icon_font(26.0)).color(ok));
                    ui.add_space(4.0);
                    ui.label(RichText::new("Tools").size(24.0).color(fg));
                });
                ui.label(RichText::new("Java and the other languages, downloaded into KavIDE's own folder (jdk/ and tools/). No admin rights needed, Windows stays untouched - it also works from a USB stick.").color(dim));
                ui.add_space(10.0);
                // ---- actions
                let missing: Vec<String> = TOOLS.iter().zip(&status).filter(|(_, f)| **f == Found::Missing).map(|(t, _)| t.id.to_string()).collect();
                let sel: Vec<String> = self.tools_ui.selected.iter().map(|s| s.to_string()).collect();
                let sel_mb: u32 = self.tools_ui.selected.iter().filter_map(|id| crate::tools::def(id)).map(|t| t.mb).sum();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add_enabled_ui(!running && !sel.is_empty(), |ui| {
                        let label = if sel.is_empty() { format!("{}  Install selected", icons::CLOUD_DOWNLOAD) } else { format!("{}  Install selected ({}, ~{})", icons::CLOUD_DOWNLOAD, sel.len(), crate::tools::size_text(sel_mb)) };
                        if primary_button(ui, theme, &label, 0.0).on_hover_text("Already installed ones are downloaded again (update / repair)").clicked() {
                            install = Some((sel.clone(), true));
                        }
                    });
                    ui.add_enabled_ui(!running && !missing.is_empty(), |ui| {
                        if secondary_button(ui, theme, &format!("Install all missing ({})", missing.len()), 0.0).clicked() {
                            install = Some((missing.clone(), false));
                        }
                    });
                    if !updates.is_empty() {
                        ui.add_enabled_ui(!running, |ui| {
                            let b = egui::Button::new(RichText::new(format!("{}  Update all ({})", icons::SYNC, updates.len())).color(Color32::BLACK)).fill(warn).min_size(Vec2::new(0.0, 28.0)).corner_radius(CornerRadius::same(3));
                            if ui.add(b).clicked() {
                                install = Some((updates.iter().map(|s| s.to_string()).collect(), true));
                            }
                        });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if checking {
                            ui.add(egui::Spinner::new().size(14.0).color(dim));
                            ui.label(RichText::new("Looking for updates ...").size(12.5).color(dim));
                        } else if ui.add(egui::Button::new(RichText::new(format!("{}  Check for updates", icons::REFRESH)).size(12.5).color(sys)).frame(false)).on_hover_text("Asks the download sites for the newest versions").clicked() {
                            self.tools_ui.refresh();
                            self.tools_ui.start_check(ui.ctx());
                        }
                        let all_sel = self.tools_ui.selected.len() == TOOLS.len();
                        if ui.add(egui::Button::new(RichText::new(if all_sel { "Select none" } else { "Select all" }).size(12.5).color(sys)).frame(false)).clicked() {
                            if all_sel {
                                self.tools_ui.selected.clear();
                            } else {
                                self.tools_ui.selected = TOOLS.iter().map(|t| t.id).collect();
                            }
                        }
                    });
                });
                ui.add_space(12.0);
                // ---- the list
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, (t, found)) in TOOLS.iter().zip(&status).enumerate() {
                    let h = 50.0;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(cw, h), Sense::click());
                    let checked = self.tools_ui.selected.contains(t.id);
                    if resp.hovered() || checked {
                        ui.painter().rect_filled(rect, CornerRadius::same(4), if checked { hover_bg.gamma_multiply(1.4) } else { hover_bg });
                    }
                    if i > 0 {
                        ui.painter().hline(rect.x_range(), rect.top(), egui::Stroke::new(1.0, line.gamma_multiply(0.5)));
                    }
                    // checkbox
                    let cb = Rect::from_center_size(Pos2::new(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0));
                    ui.painter().rect_stroke(cb, CornerRadius::same(3), egui::Stroke::new(1.2, if checked { sys } else { dim }), egui::StrokeKind::Inside);
                    if checked {
                        ui.painter().rect_filled(cb.shrink(1.0), CornerRadius::same(2), sys);
                        ui.painter().text(cb.center(), Align2::CENTER_CENTER, icons::CHECK, icon_font(13.0), theme.c("button.foreground"));
                    }
                    let x = rect.left() + 40.0;
                    ui.painter().text(Pos2::new(x, rect.top() + 16.0), Align2::LEFT_CENTER, t.name, FontId::proportional(14.5), fg);
                    let ver = self.tools_ui.versions.get(t.id).cloned().unwrap_or_default();
                    let have = if matches!(found, Found::Portable(_)) { ver.have() } else { None };
                    let sub = match &have {
                        Some(v) => format!("{}  ·  v{v}", t.what),
                        None => format!("{}  ·  ~{}", t.what, crate::tools::size_text(t.mb)),
                    };
                    ui.painter().text(Pos2::new(x, rect.top() + 35.0), Align2::LEFT_CENTER, sub, FontId::proportional(12.0), dim);
                    let upd = if matches!(found, Found::Portable(_)) { ver.update() } else { None };
                    let removing = self.tools_ui.removing.contains(t.id);
                    // status on the right
                    let live = self.tools_live.get(t.id).cloned();
                    let (ic, col, text, tip) = match (&live, found) {
                        _ if removing => (icons::TRASH, warn, "Removing ...".to_string(), String::new()),
                        (Some(Live::Installing), _) if running => (icons::SYNC, warn, "Installing ...".to_string(), String::new()),
                        (_, Found::Portable(p)) if upd.is_some() => (icons::CLOUD_DOWNLOAD, warn, format!("Update: v{}", upd.clone().unwrap_or_default()), format!("{}\nInstalled: {}\nNewest: {}", crate::tools::short(p), ver.installed, ver.latest)),
                        (Some(Live::Failed(m)), Found::Missing) => (icons::ERROR, bad, "Failed".to_string(), m.clone()),
                        (_, Found::Portable(p)) => {
                            let v = match &live {
                                Some(Live::Done(v)) if !v.is_empty() => format!("Installed  {v}"),
                                _ => "Installed".to_string(),
                            };
                            (icons::PASS, ok, v, crate::tools::short(p))
                        }
                        (_, Found::System(p)) => (icons::INFO, sys, "On this PC".to_string(), format!("{}\nNot portable: install it here too so it also works on other PCs.", p.display())),
                        (_, Found::Missing) => (icons::CIRCLE_FILLED, dim.gamma_multiply(0.6), "Not installed".to_string(), String::new()),
                    };
                    let rx = rect.right() - 12.0;
                    let tr = ui.painter().text(Pos2::new(rx, rect.center().y), Align2::RIGHT_CENTER, &text, FontId::proportional(12.5), col);
                    ui.painter().text(Pos2::new(tr.left() - 7.0, rect.center().y), Align2::RIGHT_CENTER, ic, icon_font(14.0), col);
                    // small buttons left of the status: update, uninstall (only while hovered, update always)
                    let mut bx = tr.left() - 30.0;
                    let row_hovered = resp.hovered() || ui.rect_contains_pointer(rect);
                    // painted + interact (not ui.put: that would move the rows below)
                    let btn = |ui: &mut egui::Ui, icon: &str, color: Color32, tip: &str, bx: &mut f32| -> bool {
                        let r = Rect::from_center_size(Pos2::new(*bx - 12.0, rect.center().y), Vec2::new(26.0, 26.0));
                        *bx -= 30.0;
                        let resp = ui.interact(r, ui.id().with(("tool-btn", t.id, icon)), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(r, CornerRadius::same(4), Color32::from_white_alpha(14));
                        }
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, icon, icon_font(14.0), color);
                        resp.on_hover_text(tip).clicked()
                    };
                    if !removing && !running {
                        if let Found::Portable(_) = found {
                            if row_hovered && btn(ui, icons::TRASH, dim, "Uninstall (delete its folder)", &mut bx) {
                                remove = Some(t.id);
                            }
                            if upd.is_some() && btn(ui, icons::CLOUD_DOWNLOAD, warn, "Update now", &mut bx) {
                                install = Some((vec![t.id.to_string()], true));
                            }
                        } else if *found == Found::Missing && row_hovered && btn(ui, icons::CLOUD_DOWNLOAD, sys, "Install", &mut bx) {
                            install = Some((vec![t.id.to_string()], false));
                        }
                    }
                    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
                    if resp.clicked() {
                        self.tools_ui.toggle(t.id);
                    }
                    resp.context_menu(|ui| {
                        if ui.add_enabled(!running, egui::Button::new(if *found == Found::Missing { "Install" } else { "Reinstall / update" })).clicked() {
                            install = Some((vec![t.id.to_string()], *found != Found::Missing));
                            ui.close_menu();
                        }
                        if let Found::Portable(p) | Found::System(p) = found {
                            if ui.button("Show in file explorer").clicked() {
                                self.reveal_in_os(p);
                                ui.close_menu();
                            }
                        }
                        if let Found::Portable(_) = found {
                            if ui.add_enabled(!running && !removing, egui::Button::new("Uninstall ...")).clicked() {
                                remove = Some(t.id);
                                ui.close_menu();
                            }
                        }
                    });
                }
                ui.spacing_mut().item_spacing.y = 6.0;
                // ---- installer output
                let log = self.tools_log(14);
                if running || !log.is_empty() {
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if running { "Installing ..." } else { "Installer output" }).size(15.0).color(fg));
                        if running {
                            ui.add(egui::Spinner::new().size(14.0).color(warn));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new(format!("{}  Open in terminal", icons::TERMINAL)).size(12.5).color(sys)).frame(false)).clicked() {
                                if let Some(i) = self.tools_log_term.and_then(|id| self.terminals.iter().position(|t| t.id == id)) {
                                    self.active_term = i;
                                    self.panel_visible = true;
                                    self.panel_tab = crate::app::PanelTab::Terminal;
                                }
                            }
                        });
                    });
                    egui::Frame::new().fill(theme.c("terminal.background")).corner_radius(CornerRadius::same(4)).inner_margin(Margin::same(10)).show(ui, |ui| {
                        ui.set_width(cw - 20.0);
                        for l in &log {
                            let c = if l.contains(" OK ") || l.starts_with("Done") {
                                ok
                            } else if l.contains("FAIL") || l.contains("failed") {
                                bad
                            } else if l.contains("installing") {
                                warn
                            } else {
                                dim
                            };
                            ui.label(RichText::new(l).monospace().size(12.0).color(c));
                        }
                    });
                }
            });
        });
        if let Some((names, force)) = install {
            self.install_from_tab(names, force);
        }
        if let Some(id) = remove {
            self.tools_ui.confirm_remove = Some(id);
        }
        // ---- "Uninstall?" question
        if let Some(id) = self.tools_ui.confirm_remove {
            let t = crate::tools::def(id).unwrap();
            let dir = match crate::tools::find(t, &self.settings.str("java.home")) {
                Found::Portable(p) => p,
                _ => {
                    self.tools_ui.confirm_remove = None;
                    return;
                }
            };
            let mut close = false;
            let modal = egui::Modal::new(Id::new("tool-uninstall")).show(ui.ctx(), |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new(format!("Uninstall {}?", t.name)).size(17.0).color(fg));
                ui.add_space(6.0);
                ui.label(RichText::new(format!("This deletes {} (~{}).\nYou can install it again any time in this tab.", crate::tools::short(&dir), crate::tools::size_text(t.mb))).color(dim));
                if id == "jdk" {
                    ui.label(RichText::new("Without Java, Java projects can't be built and completion stops.").color(warn));
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let b = egui::Button::new(RichText::new(format!("{}  Uninstall", icons::TRASH)).color(Color32::WHITE)).fill(bad).min_size(Vec2::new(0.0, 28.0)).corner_radius(CornerRadius::same(3));
                    if ui.add(b).clicked() {
                        self.uninstall_tool(id);
                        close = true;
                    }
                    if secondary_button(ui, theme, "Cancel", 0.0).clicked() {
                        close = true;
                    }
                });
            });
            if close || modal.should_close() {
                self.tools_ui.confirm_remove = None;
            }
        }
    }

    fn welcome(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let fg = theme.c("foreground");
        let dim = theme.c("descriptionForeground");
        let link = theme.c("textLink.foreground");
        let hover_bg = theme.c("list.hoverBackground");
        let line = theme.c("welcomePage.tileBorder");
        egui::ScrollArea::vertical().id_salt("welcome").auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width();
            let cw = (w - 80.0).clamp(380.0, 760.0);
            let margin = ((w - cw) / 2.0).max(20.0);
            egui::Frame::new().inner_margin(Margin { left: margin as i8, right: 0, top: 48, bottom: 30 }).show(ui, |ui| {
                ui.set_width(cw);
                ui.spacing_mut().item_spacing.y = 6.0;
                // ---- header: one quiet line
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icons::COFFEE).font(icon_font(30.0)).color(Color32::from_rgb(0xe8, 0xa1, 0x3c)));
                    ui.add_space(4.0);
                    ui.label(RichText::new("Kav IDE").size(26.0).color(fg));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).size(12.0).color(dim));
                    });
                });
                ui.add_space(14.0);
                // ---- actions: one row of buttons
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let acts = [
                        (icons::ADD, "New Project", "project.new", true),
                        (icons::FOLDER_OPENED, "Open Project", "project.open", false),
                        (icons::FOLDER, "Open Folder", "workbench.action.files.openFolder", false),
                        (icons::GO_TO_FILE, "Open File", "workbench.action.files.openFile", false),
                    ];
                    for (ic, label, cmd, primary) in acts {
                        let (bg, tc) = if primary { (theme.c("button.background"), theme.c("button.foreground")) } else { (theme.c("button.secondaryBackground"), theme.c("button.secondaryForeground")) };
                        let b = egui::Button::new(RichText::new(format!("{ic}  {label}")).size(13.5).color(tc)).fill(bg).corner_radius(CornerRadius::same(4)).min_size(Vec2::new(0.0, 32.0));
                        let r = ui.add(b);
                        let r = match self.kb.label(cmd) {
                            Some(k) => r.on_hover_text(k),
                            None => r,
                        };
                        if r.clicked() {
                            self.pending_cmds.push(cmd.into());
                        }
                    }
                });
                ui.add_space(28.0);
                // ---- projects
                let projects = crate::project::list_projects_full();
                let q = self.welcome_filter.trim().to_lowercase();
                let shown: Vec<_> = projects
                    .iter()
                    .filter(|(p, lang, _)| {
                        q.is_empty()
                            || p.file_name().map(|n| n.to_string_lossy().to_lowercase().contains(&q)).unwrap_or(false)
                            || lang.contains(&q)
                            || crate::project::template(lang).map(|t| t.name.to_lowercase().contains(&q)).unwrap_or(false)
                    })
                    .cloned()
                    .collect();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Projects").size(16.0).color(fg));
                    if !projects.is_empty() {
                        ui.add_space(2.0);
                        ui.label(RichText::new(format!("{}", projects.len())).size(12.0).color(dim));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new(icons::LINK_EXTERNAL).font(icon_font(14.0)).color(dim)).frame(false)).on_hover_text("Show the Projects folder in the file explorer").clicked() {
                            let dir = crate::project::projects_dir();
                            let _ = std::fs::create_dir_all(&dir);
                            self.reveal_in_os(&dir);
                        }
                        // the filter is only worth its space with a longer list
                        if projects.len() > 5 || !self.welcome_filter.is_empty() {
                            ui.add(egui::TextEdit::singleline(&mut self.welcome_filter).id(Id::new("welcome-filter")).hint_text(format!("{}  Filter", icons::SEARCH)).desired_width(180.0).margin(Margin::symmetric(6, 3)));
                        }
                    });
                });
                ui.add_space(2.0);
                let current = self.workspace();
                let mut action: Option<(&str, PathBuf)> = None;
                ui.spacing_mut().item_spacing.y = 0.0;
                if projects.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new("No projects yet. New Project creates one in the Projects folder next to KavIDE.exe.").color(dim));
                } else if shown.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new("No project matches the filter.").color(dim));
                }
                let row_w = cw;
                for (k, (p, lang, t)) in shown.iter().enumerate() {
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let tpl = crate::project::template(lang);
                    let (rect, r) = ui.allocate_exact_size(Vec2::new(row_w, 40.0), Sense::click());
                    let hot = ui.rect_contains_pointer(rect);
                    if hot {
                        ui.painter().rect_filled(rect, CornerRadius::same(4), hover_bg);
                    } else if k > 0 {
                        ui.painter().line_segment([Pos2::new(rect.left() + 8.0, rect.top()), Pos2::new(rect.right() - 8.0, rect.top())], Stroke::new(1.0, line.gamma_multiply(0.6)));
                    }
                    let (ic, icol) = match tpl {
                        Some(t) => icons::file_icon(t.main.rsplit('/').next().unwrap_or("")),
                        None => (icons::FOLDER, link),
                    };
                    let icol = if icol == Color32::TRANSPARENT { fg } else { icol };
                    let cy = rect.center().y;
                    ui.painter().text(Pos2::new(rect.left() + 18.0, cy), Align2::CENTER_CENTER, ic, icon_font(18.0), icol);
                    let nr = ui.painter().text(Pos2::new(rect.left() + 38.0, cy), Align2::LEFT_CENTER, &name, FontId::proportional(14.5), fg);
                    let mut x = nr.right() + 10.0;
                    let lr = ui.painter().text(Pos2::new(x, cy), Align2::LEFT_CENTER, tpl.map(|t| t.name).unwrap_or("Folder"), FontId::proportional(12.0), dim);
                    x = lr.right() + 8.0;
                    if current.as_ref() == Some(p) {
                        let br = Rect::from_min_size(Pos2::new(x, cy - 8.0), Vec2::new(40.0, 16.0));
                        ui.painter().rect_filled(br, CornerRadius::same(8), theme.c("badge.background"));
                        ui.painter().text(br.center(), Align2::CENTER_CENTER, "open", FontId::proportional(11.0), theme.c("badge.foreground"));
                    }
                    // right side: age, or the actions while hovered
                    let mut rx = rect.right() - 8.0;
                    if hot {
                        for (aic, tip, what) in [(icons::TRASH, "Delete (recycle bin)", "delete"), (icons::LINK_EXTERNAL, "Show in file explorer", "reveal"), (icons::GEAR, "Rename / edit project", "edit")] {
                            let br = Rect::from_center_size(Pos2::new(rx - 13.0, cy), Vec2::new(26.0, 26.0));
                            let col = if what == "delete" { theme.c("editorError.foreground") } else { dim };
                            // painted + interacted by hand: ui.put would move the layout cursor
                            let b = ui.interact(br, Id::new(("welcome-act", what, k)), Sense::click());
                            if b.hovered() {
                                ui.painter().rect_filled(br, CornerRadius::same(4), theme.c("toolbar.hoverBackground"));
                            }
                            ui.painter().text(br.center(), Align2::CENTER_CENTER, aic, icon_font(15.0), if b.hovered() && what != "delete" { fg } else { col });
                            if b.on_hover_text(tip).clicked() {
                                action = Some((what, p.clone()));
                            }
                            rx -= 28.0;
                        }
                    } else {
                        ui.painter().text(Pos2::new(rx, cy), Align2::RIGHT_CENTER, crate::project::ago(*t), FontId::proportional(12.0), dim);
                    }
                    if r.clicked() && action.is_none() {
                        action = Some(("open", p.clone()));
                    }
                    r.context_menu(|ui| {
                        ui.set_min_width(190.0);
                        for (label, what) in [("Open", "open"), ("Rename...", "rename"), ("Edit Project Settings...", "edit"), ("Show in File Explorer", "reveal")] {
                            if ui.button(label).clicked() {
                                action = Some((what, p.clone()));
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button(RichText::new("Delete...").color(theme.c("editorError.foreground"))).clicked() {
                            action = Some(("delete", p.clone()));
                            ui.close_menu();
                        }
                    });
                }
                ui.spacing_mut().item_spacing.y = 6.0;
                if let Some((what, p)) = action {
                    match what {
                        "open" => self.open_project(&p),
                        "rename" => self.ask_edit_project(&p, true),
                        "edit" => self.ask_edit_project(&p, false),
                        "reveal" => self.reveal_in_os(&p),
                        "delete" => self.ask_delete_project(&p),
                        _ => {}
                    }
                }
                // ---- recent folders outside Projects (only when there are some)
                let pdir = crate::project::projects_dir();
                let recent: Vec<PathBuf> = self.recent_folders.iter().filter(|f| f.parent() != Some(pdir.as_path())).take(5).cloned().collect();
                if !recent.is_empty() {
                    ui.add_space(24.0);
                    ui.label(RichText::new("Recent folders").size(16.0).color(fg));
                    for f in &recent {
                        let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        ui.horizontal(|ui| {
                            if ui.add(egui::Button::new(RichText::new(format!("{}  {name}", icons::FOLDER)).color(link)).frame(false)).clicked() {
                                self.open_folder(f);
                            }
                            ui.label(RichText::new(f.parent().map(|p| p.display().to_string()).unwrap_or_default()).size(12.0).color(dim));
                        });
                    }
                }
                // ---- footer: customize links in one line + the startup switch
                ui.add_space(30.0);
                let (sep_r, _) = ui.allocate_exact_size(Vec2::new(cw, 1.0), Sense::hover());
                ui.painter().line_segment([sep_r.left_center(), sep_r.right_center()], Stroke::new(1.0, line.gamma_multiply(0.6)));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for (ic, label, cmd) in [
                        (icons::COLOR_MODE, "Theme", "workbench.action.selectTheme"),
                        (icons::SETTINGS_GEAR, "Settings", "workbench.action.openSettings"),
                        (icons::KEYBOARD, "Controls", "workbench.action.openKeybindingsEditor"),
                        (icons::TERMINAL, "Terminal Mode", "workbench.action.toggleTuiMode"),
                    ] {
                        if ui.add(egui::Button::new(RichText::new(format!("{ic} {label}")).size(12.5).color(dim)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            self.pending_cmds.push(cmd.into());
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut show = self.settings.str("workbench.startupEditor") == "welcomePage";
                        if ui.checkbox(&mut show, RichText::new("Show at startup").size(12.5).color(dim)).changed() {
                            self.settings.set("workbench.startupEditor", serde_json::json!(if show { "welcomePage" } else { "none" }));
                        }
                    });
                });
            });
        });
    }

    /// "Edit Project": name (renames the folder), language, build / run commands.
    fn edit_project_ui(&mut self, ctx: &egui::Context, theme: &Theme) {
        let Some(mut d) = self.edit_project.take() else { return };
        let mut close = false;
        let mut save = false;
        let fg = theme.c("foreground");
        let dim = theme.c("descriptionForeground");
        let screen = ctx.screen_rect();
        egui::Area::new(Id::new("editproj-dim")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(90));
            if resp.clicked() {
                close = true;
            }
        });
        egui::Area::new(Id::new("editproj")).order(egui::Order::Foreground).anchor(Align2::CENTER_TOP, Vec2::new(0.0, 90.0)).show(ctx, |ui| {
            egui::Frame::new()
                .fill(theme.c("editorWidget.background"))
                .stroke(Stroke::new(1.0, theme.c("widget.border")))
                .corner_radius(CornerRadius::same(8))
                .shadow(egui::epaint::Shadow { offset: [0, 4], blur: 20, spread: 0, color: Color32::from_black_alpha(120) })
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(480.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(icons::GEAR).font(icon_font(22.0)).color(theme.c("activityBarBadge.background")));
                        ui.add_space(6.0);
                        ui.label(RichText::new("Edit Project").size(16.0).strong().color(fg));
                    });
                    ui.label(RichText::new(d.root.display().to_string()).size(12.0).color(dim));
                    ui.add_space(4.0);
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.label(RichText::new("Name (renames the folder)").color(dim));
                    let r = ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(f32::INFINITY).margin(Margin::symmetric(6, 4)));
                    if d.focus == 1 {
                        r.request_focus();
                        d.focus = 0;
                    }
                    if r.lost_focus() && enter {
                        save = true;
                    }
                    if d.has_lang {
                        ui.label(RichText::new("Language").color(dim));
                        let cur = crate::project::TEMPLATES[d.lang].name;
                        egui::ComboBox::from_id_salt("editproj-lang").selected_text(cur).width(ui.available_width()).height(320.0).show_ui(ui, |ui| {
                            for (i, t) in crate::project::TEMPLATES.iter().enumerate() {
                                ui.selectable_value(&mut d.lang, i, t.name);
                            }
                        });
                        let java = crate::project::TEMPLATES[d.lang].id == "java";
                        ui.label(RichText::new("Build command (Ctrl+Shift+B)").color(dim));
                        let r = ui.add_enabled(!java, egui::TextEdit::singleline(&mut d.build).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY).margin(Margin::symmetric(6, 4)));
                        if d.focus == 2 {
                            r.request_focus();
                            d.focus = 0;
                        }
                        ui.label(RichText::new("Run command (F5)").color(dim));
                        ui.add_enabled(!java, egui::TextEdit::singleline(&mut d.run).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY).margin(Margin::symmetric(6, 4)));
                        ui.add_enabled(!java, egui::Checkbox::new(&mut d.run_builds, "The run command builds by itself (skip the build step on F5)"));
                        ui.label(RichText::new(if java { "Java projects are built and run by the portable JDK." } else { "$name = project name, $root = project folder, $sources = all source files" }).size(12.0).color(dim));
                    } else {
                        ui.label(RichText::new("This folder has no kav.json: only the name can be changed.").size(12.0).color(dim));
                    }
                    if let Some(e) = &d.error {
                        ui.label(RichText::new(e).color(theme.c("editorError.foreground")));
                    }
                    ui.add_space(4.0);
                    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 28.0), Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if ui.add(egui::Button::new(RichText::new("Cancel").color(theme.c("button.secondaryForeground"))).fill(theme.c("button.secondaryBackground")).min_size(Vec2::new(80.0, 26.0))).clicked() {
                            close = true;
                        }
                        if ui.add(egui::Button::new(RichText::new("Save").color(theme.c("button.foreground"))).fill(theme.c("button.background")).min_size(Vec2::new(80.0, 26.0))).clicked() {
                            save = true;
                        }
                    });
                });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if save {
            match self.apply_project_edit(&d) {
                Ok(_) => {
                    self.toast(format!("Project '{}' saved.", d.name.trim()), Level::Info);
                    return;
                }
                Err(e) => d.error = Some(e),
            }
        } else if close {
            return;
        }
        self.edit_project = Some(d);
    }

    // ================================================================ modal dialogs
    /// "New Project": name + language (searchable dropdown) → Projects/<name>.
    fn new_project_ui(&mut self, ctx: &egui::Context, theme: &Theme) {
        let Some(mut d) = self.new_project.take() else { return };
        let was_open = d.list_open;
        let templates = crate::project::TEMPLATES;
        let mut close = false;
        let mut create = false;
        // languages that match the search
        let shown: Vec<usize> = crate::project::search(&d.search);
        if !shown.contains(&d.hover) {
            d.hover = shown.first().copied().unwrap_or(d.lang);
        }
        let screen = ctx.screen_rect();
        egui::Area::new(Id::new("newproj-dim")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(90));
            if resp.clicked() && !d.list_open {
                close = true;
            }
        });
        let fg = theme.c("foreground");
        let dim = theme.c("descriptionForeground");
        let input_bg = theme.c("input.background");
        let border = theme.c("widget.border");
        let accent = theme.c("focusBorder");
        // own id per state: egui keeps an area's old size otherwise (tall after closing the list)
        egui::Area::new(Id::new("newproj"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 90.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme.c("editorWidget.background"))
                    .stroke(Stroke::new(1.0, border))
                    .corner_radius(CornerRadius::same(8))
                    .shadow(egui::epaint::Shadow { offset: [0, 4], blur: 20, spread: 0, color: Color32::from_black_alpha(120) })
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(460.0);
                        ui.spacing_mut().item_spacing.y = 8.0;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(icons::NEW_FOLDER).font(icon_font(24.0)).color(theme.c("activityBarBadge.background")));
                            ui.add_space(6.0);
                            ui.label(RichText::new("New Project").size(16.0).strong().color(fg));
                        });
                        ui.add_space(2.0);
                        // ---- name
                        ui.label(RichText::new("Name").color(dim));
                        let name_id = Id::new("newproj-name");
                        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let r = ui.add(egui::TextEdit::singleline(&mut d.name).id(name_id).hint_text("MyApp").desired_width(f32::INFINITY).margin(Margin::symmetric(6, 4)));
                        if d.focus {
                            r.request_focus();
                            d.focus = false;
                        }
                        if r.changed() {
                            d.error = None;
                        }
                        if r.lost_focus() && enter && !d.list_open {
                            create = true;
                        }
                        // ---- language dropdown
                        ui.add_space(2.0);
                        ui.label(RichText::new("Language").color(dim));
                        let cur = &templates[d.lang];
                        let (ic, icol) = icons::file_icon(cur.main.rsplit('/').next().unwrap_or(""));
                        let icol = if icol == Color32::TRANSPARENT { fg } else { icol };
                        let w = ui.available_width();
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
                        let stroke = if d.list_open || resp.hovered() { accent } else { border };
                        ui.painter().rect(rect, CornerRadius::same(3), input_bg, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
                        ui.painter().text(Pos2::new(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, ic, icon_font(15.0), icol);
                        ui.painter().text(Pos2::new(rect.left() + 32.0, rect.center().y), Align2::LEFT_CENTER, cur.name, FontId::proportional(14.0), fg);
                        ui.painter().text(Pos2::new(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, icons::CHEVRON_DOWN, icon_font(14.0), dim);
                        if resp.clicked() {
                            d.list_open = !d.list_open;
                            d.search.clear();
                            d.hover = d.lang;
                        }
                        if d.list_open {
                            // keys for the list (before the search box sees them)
                            let (down, up, pick, esc) = ui.input_mut(|i| {
                                (
                                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                                    i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                                )
                            });
                            let pos = shown.iter().position(|i| *i == d.hover).unwrap_or(0);
                            if down && !shown.is_empty() {
                                d.hover = shown[(pos + 1) % shown.len()];
                            }
                            if up && !shown.is_empty() {
                                d.hover = shown[(pos + shown.len() - 1) % shown.len()];
                            }
                            if pick && !shown.is_empty() {
                                d.lang = d.hover;
                                d.list_open = false;
                            }
                            if esc {
                                d.list_open = false;
                            }
                            egui::Frame::new().fill(input_bg).stroke(Stroke::new(1.0, accent)).corner_radius(CornerRadius::same(3)).inner_margin(Margin::same(6)).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let sr = ui.add(egui::TextEdit::singleline(&mut d.search).id(Id::new("newproj-search")).hint_text(format!("{}  Search languages", icons::SEARCH)).desired_width(f32::INFINITY));
                                if d.list_open {
                                    sr.request_focus();
                                }
                                egui::ScrollArea::vertical().max_height(230.0).auto_shrink([false, true]).show(ui, |ui| {
                                    if shown.is_empty() {
                                        ui.label(RichText::new("No language matches.").color(dim));
                                    }
                                    for i in &shown {
                                        let t = &templates[*i];
                                        let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
                                        let hot = *i == d.hover;
                                        if hot || r.hovered() {
                                            ui.painter().rect_filled(rect, CornerRadius::same(3), theme.c("list.activeSelectionBackground"));
                                        }
                                        if r.hovered() && ui.input(|i| i.pointer.delta().length() > 0.0) {
                                            d.hover = *i;
                                        }
                                        if hot && (down || up) {
                                            r.scroll_to_me(None);
                                        }
                                        let (ic, icol) = icons::file_icon(t.main.rsplit('/').next().unwrap_or(""));
                                        let icol = if icol == Color32::TRANSPARENT { fg } else { icol };
                                        ui.painter().text(Pos2::new(rect.left() + 8.0, rect.center().y), Align2::LEFT_CENTER, ic, icon_font(15.0), icol);
                                        ui.painter().text(Pos2::new(rect.left() + 30.0, rect.center().y), Align2::LEFT_CENTER, t.name, FontId::proportional(14.0), fg);
                                        // is the compiler / interpreter there?
                                        let (st, sc) = if t.tool.is_empty() {
                                            ("built in".to_string(), dim)
                                        } else if crate::project::which(t.tool).is_some() {
                                            (format!("{} {}", icons::CHECK, t.tool), theme.c("testing.iconPassed"))
                                        } else {
                                            (format!("needs {}", t.tool), theme.c("editorWarning.foreground"))
                                        };
                                        ui.painter().text(Pos2::new(rect.right() - 8.0, rect.center().y), Align2::RIGHT_CENTER, st, FontId::proportional(12.0), sc);
                                        if *i == d.lang {
                                            ui.painter().text(Pos2::new(rect.left() + 22.0 + 8.0 + ui.fonts(|f| f.layout_no_wrap(t.name.to_string(), FontId::proportional(14.0), fg).size().x) + 8.0, rect.center().y), Align2::LEFT_CENTER, icons::CHECK, icon_font(13.0), accent);
                                        }
                                        if r.clicked() {
                                            d.lang = *i;
                                            d.list_open = false;
                                        }
                                    }
                                });
                            });
                        }
                        // ---- where + what
                        let t = &templates[d.lang];
                        let shown_name = if d.name.trim().is_empty() { "<name>".to_string() } else { d.name.trim().to_string() };
                        ui.add_space(2.0);
                        ui.label(RichText::new(format!("{}  Projects\\{shown_name}", icons::FOLDER)).color(dim));
                        let what = if t.build.is_empty() && t.id != "java" { format!("Start file: {}   ·   run: {}", t.main, t.run.replace("$name", &shown_name)) } else { format!("Start file: {}", t.main) };
                        ui.label(RichText::new(what).size(12.0).color(dim));
                        if let Some(m) = crate::project::missing_tool(t) {
                            ui.label(RichText::new(format!("{}  {m}", icons::WARNING)).size(12.0).color(theme.c("editorWarning.foreground")));
                        }
                        let problem = if d.name.trim().is_empty() { None } else { crate::project::name_problem(&d.name) };
                        if let Some(e) = d.error.as_ref().or(problem.as_ref()) {
                            ui.label(RichText::new(e).color(theme.c("editorError.foreground")));
                        }
                        ui.add_space(4.0);
                        ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 28.0), Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let cancel = egui::Button::new(RichText::new("Cancel").color(theme.c("button.secondaryForeground"))).fill(theme.c("button.secondaryBackground"));
                            if ui.add(cancel.min_size(Vec2::new(80.0, 26.0)).corner_radius(CornerRadius::same(3))).clicked() {
                                close = true;
                            }
                            let ok = egui::Button::new(RichText::new("Create").color(theme.c("button.foreground"))).fill(theme.c("button.background"));
                            if ui.add(ok.min_size(Vec2::new(80.0, 26.0)).corner_radius(CornerRadius::same(3))).clicked() {
                                create = true;
                            }
                        });
                    });
            });
        if !d.list_open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if create {
            let lang = templates[d.lang].id;
            match self.create_project(&d.name, lang) {
                Ok(_) => return,
                Err(e) => {
                    d.error = Some(e);
                    d.focus = true;
                }
            }
        }
        if !close {
            if d.list_open != was_open {
                // the dialog changes its height: draw again right away
                ctx.request_repaint();
            }
            self.new_project = Some(d);
        }
    }

    fn modal_ui(&mut self, ctx: &egui::Context, theme: &Theme) {
        let Some(m) = self.modal.as_mut() else { return };
        let mut result: Option<String> = None;
        // dim background
        let screen = ctx.screen_rect();
        egui::Area::new(Id::new("modal-dim")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(90));
        });
        let buttons: Vec<(&str, &str)> = match &m.kind {
            ModalKind::CloseDirty(_) | ModalKind::QuitDirty => vec![("Save", "save"), ("Don't Save", "discard"), ("Cancel", "cancel")],
            ModalKind::Delete(_) | ModalKind::DeleteProject(_) => vec![("Move to Recycle Bin", "ok"), ("Cancel", "cancel")],
            ModalKind::NewClass(_) => vec![("Create", "ok"), ("Cancel", "cancel")],
            ModalKind::Info => vec![("Copy", "copy"), ("OK", "cancel")],
        };
        egui::Area::new(Id::new("modal"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 120.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme.c("editorWidget.background"))
                    .stroke(Stroke::new(1.0, theme.c("widget.border")))
                    .corner_radius(CornerRadius::same(8))
                    .shadow(egui::epaint::Shadow { offset: [0, 4], blur: 20, spread: 0, color: Color32::from_black_alpha(120) })
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(440.0);
                        ui.spacing_mut().item_spacing.y = 10.0;
                        ui.horizontal(|ui| {
                            let (ic, col) = match &m.kind {
                                ModalKind::Info => (icons::INFO, theme.c("editorInfo.foreground")),
                                ModalKind::NewClass(_) => (icons::COFFEE, theme.c("activityBarBadge.background")),
                                _ => (icons::WARNING, theme.c("editorWarning.foreground")),
                            };
                            ui.label(RichText::new(ic).font(icon_font(30.0)).color(col));
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&m.title).size(15.0).strong().color(theme.c("foreground")));
                                ui.label(RichText::new(&m.message).color(theme.c("foreground")));
                            });
                        });
                        if let Some(inp) = m.input.as_mut() {
                            let r = ui.add(egui::TextEdit::singleline(inp).desired_width(f32::INFINITY).hint_text("MyClass"));
                            if m.focus {
                                r.request_focus();
                                m.focus = false;
                            }
                            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                result = Some("ok".into());
                            }
                        }
                        ui.add_space(4.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for (i, (label, id)) in buttons.iter().enumerate().rev() {
                                let primary = i == 0;
                                let b = if primary {
                                    egui::Button::new(RichText::new(*label).color(theme.c("button.foreground"))).fill(theme.c("button.background"))
                                } else {
                                    egui::Button::new(RichText::new(*label).color(theme.c("button.secondaryForeground"))).fill(theme.c("button.secondaryBackground"))
                                };
                                let r = ui.add(b.min_size(Vec2::new(80.0, 26.0)).corner_radius(CornerRadius::same(3)));
                                if primary && m.focus && m.input.is_none() {
                                    r.request_focus();
                                    m.focus = false;
                                }
                                if r.clicked() {
                                    result = Some(id.to_string());
                                }
                            }
                        });
                    });
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            result = Some("cancel".into());
        }
        let Some(choice) = result else { return };
        let m = self.modal.take().unwrap();
        match (m.kind, choice.as_str()) {
            (_, "cancel") => {}
            (ModalKind::CloseDirty(id), "save") => {
                if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                    if self.save_tab(i, false) {
                        self.close_tab_id(id, true);
                    }
                }
            }
            (ModalKind::CloseDirty(id), "discard") => self.close_tab_id(id, true),
            (ModalKind::QuitDirty, c) => {
                if c == "save" {
                    self.save_all(true);
                    if self.tabs.iter().any(|t| t.doc().map(|d| d.dirty).unwrap_or(false)) {
                        return;
                    }
                }
                self.allow_close = true;
                self.save_session();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            (ModalKind::Delete(p), "ok") => {
                let _ = self.delete_path(&p);
            }
            (ModalKind::DeleteProject(p), "ok") => {
                self.delete_project(&p);
            }
            (ModalKind::NewClass(dir), "ok") => {
                let name = m.input.unwrap_or_default();
                self.create_java_class(&dir, &name);
            }
            (ModalKind::Info, "copy") => ctx.copy_text(m.message.clone()),
            _ => {}
        }
    }

    /// Files dragged in from Windows: a hint while hovering, open them when dropped
    /// (the explorer already took the ones dropped onto it).
    fn drop_ui(&mut self, ctx: &egui::Context, theme: &Theme) {
        let dropped: Vec<PathBuf> = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files)).into_iter().filter_map(|f| f.path).collect();
        if !dropped.is_empty() {
            self.open_dropped(dropped);
        }
        let hovering = ctx.input(|i| i.raw.hovered_files.len());
        if hovering == 0 {
            return;
        }
        let over_side = crate::paths::os_cursor(ctx).map(|p| !self.editor_rect.contains(p)).unwrap_or(false);
        if over_side && self.explorer.root.is_some() {
            return; // the explorer shows its own drop target
        }
        let r = self.editor_rect.shrink(12.0);
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("drop-hint")));
        let accent = theme.c("focusBorder");
        painter.rect_filled(r, 8.0, theme.c("editor.background").gamma_multiply(0.85));
        painter.rect_stroke(r, 8.0, Stroke::new(2.0, accent), egui::StrokeKind::Inside);
        let msg = if hovering == 1 { "Drop to open the file".to_string() } else { format!("Drop to open {hovering} files") };
        painter.text(r.center() - Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, icons::FILES, FontId::proportional(34.0), accent);
        painter.text(r.center() + Vec2::new(0.0, 22.0), Align2::CENTER_CENTER, msg, FontId::proportional(17.0), theme.c("editor.foreground"));
        let sub = if self.explorer.root.is_some() { "drop onto the Explorer to copy into the project" } else { "a folder opens as workspace" };
        painter.text(r.center() + Vec2::new(0.0, 46.0), Align2::CENTER_CENTER, sub, FontId::proportional(13.0), theme.c("descriptionForeground"));
        ctx.request_repaint();
    }

    /// The update popup: new version / downloading / done / failed.
    fn update_ui(&mut self, ctx: &egui::Context, theme: &Theme) {
        use crate::update::State;
        if !self.updater.popup {
            return;
        }
        let fg = theme.c("foreground");
        let dim = theme.c("descriptionForeground");
        let accent = theme.c("textLink.foreground");
        let state = self.updater.state.clone();
        let mut close = false;
        let modal = egui::Modal::new(Id::new("kav-update")).show(ctx, |ui| {
            ui.set_width(460.0);
            match &state {
                State::Available(rel) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(icons::CLOUD_DOWNLOAD).font(icon_font(22.0)).color(accent));
                        ui.label(RichText::new(format!("KavIDE v{} is out", rel.version)).size(18.0).color(fg));
                    });
                    ui.label(RichText::new(format!("You have v{}.  Download: {}", crate::update::current(), crate::update::size_text(rel.size))).color(dim));
                    ui.add_space(8.0);
                    egui::Frame::new().fill(theme.c("editor.background")).corner_radius(CornerRadius::same(4)).inner_margin(Margin::same(10)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                            for (l, head) in crate::update::note_lines(&rel.notes) {
                                if head {
                                    ui.add_space(4.0);
                                    ui.label(RichText::new(l).size(14.0).color(fg).family(crate::fonts::bold()));
                                } else {
                                    ui.label(RichText::new(l).size(12.5).color(fg));
                                }
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.label(RichText::new("Your settings, projects and tools stay as they are.").size(12.0).color(dim));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, theme, &format!("{}  Update now", icons::CLOUD_DOWNLOAD), 0.0).clicked() {
                            self.updater.start_install(ctx);
                        }
                        if secondary_button(ui, theme, "Later", 0.0).clicked() {
                            close = true;
                        }
                        if ui.add(egui::Button::new(RichText::new("Skip this version").size(12.5).color(dim)).frame(false)).clicked() {
                            self.settings.set("update.skipVersion", serde_json::json!(rel.version.clone()));
                            close = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if !rel.page.is_empty() && ui.add(egui::Button::new(RichText::new(icons::LINK_EXTERNAL).font(icon_font(14.0)).color(dim)).frame(false)).on_hover_text("Open the release page").clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(rel.page.clone()));
                            }
                        });
                    });
                }
                State::Downloading(rel) => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(18.0).color(accent));
                        ui.label(RichText::new(format!("Downloading KavIDE v{} ...", rel.version)).size(16.0).color(fg));
                    });
                    ui.label(RichText::new(format!("{}  -  you can keep working.", crate::update::size_text(rel.size))).color(dim));
                    ui.add_space(8.0);
                    if secondary_button(ui, theme, "Hide", 0.0).clicked() {
                        close = true;
                    }
                }
                State::Ready(v) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(icons::PASS).font(icon_font(22.0)).color(Color32::from_rgb(0x89, 0xd1, 0x85)));
                        ui.label(RichText::new(format!("KavIDE v{v} is installed")).size(18.0).color(fg));
                    });
                    ui.label(RichText::new("Restart to use it. Open files and the session come back.").color(dim));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, theme, "Restart now", 0.0).clicked() {
                            self.restart_after_update();
                            close = true;
                        }
                        if secondary_button(ui, theme, "Later", 0.0).clicked() {
                            close = true;
                        }
                    });
                }
                State::Failed(e) => {
                    ui.label(RichText::new("The update did not work").size(18.0).color(fg));
                    ui.label(RichText::new(e).color(theme.c("errorForeground")));
                    ui.add_space(6.0);
                    ui.label(RichText::new("KavIDE still works as before. You can also download the zip from the releases page.").color(dim));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, theme, "OK", 0.0).clicked() {
                            close = true;
                        }
                        if secondary_button(ui, theme, "Releases page", 0.0).clicked() {
                            ctx.open_url(egui::OpenUrl::new_tab(format!("https://github.com/{}/releases", crate::update::REPO)));
                            close = true;
                        }
                    });
                }
                _ => close = true,
            }
        });
        if close || modal.should_close() {
            self.updater.popup = false;
        }
    }

    fn toasts_ui(&mut self, ctx: &egui::Context, theme: &Theme) {
        let t = ctx.input(|i| i.time);
        self.toasts.retain(|(_, lv, t0)| t - t0 < if *lv == Level::Error { 9.0 } else { 5.0 });
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        let mut remove = None;
        egui::Area::new(Id::new("toasts")).order(egui::Order::Tooltip).anchor(Align2::RIGHT_BOTTOM, Vec2::new(-12.0, -(STATUS_H + 12.0))).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let anim = self.anim;
            for (i, (msg, lv, t0)) in self.toasts.iter().enumerate().rev().take(4) {
                let k = if anim > 0.0 { crate::workbench::ease_out(((t - t0) as f32) / (anim * 1.6)) } else { 1.0 };
                if k < 1.0 {
                    ui.ctx().request_repaint();
                }
                ui.scope(|ui| {
                ui.multiply_opacity(k);
                egui::Frame::new()
                    .outer_margin(Margin { left: ((1.0 - k) * 40.0) as i8, ..Default::default() })
                    .fill(theme.c("notifications.background"))
                    .stroke(Stroke::new(1.0, theme.c("notifications.border")))
                    .corner_radius(CornerRadius::same(4))
                    .shadow(egui::epaint::Shadow { offset: [0, 2], blur: 12, spread: 0, color: Color32::from_black_alpha(100) })
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(380.0);
                        ui.horizontal(|ui| {
                            let (ic, col) = match lv {
                                Level::Info => (icons::INFO, theme.c("editorInfo.foreground")),
                                Level::Warn => (icons::WARNING, theme.c("editorWarning.foreground")),
                                Level::Error => (icons::ERROR, theme.c("editorError.foreground")),
                            };
                            ui.label(RichText::new(ic).font(icon_font(16.0)).color(col));
                            ui.add(egui::Label::new(RichText::new(msg).color(theme.c("notifications.foreground"))).wrap());
                            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                                if icon_button(ui, theme, icons::CLOSE, "", 13.0).clicked() {
                                    remove = Some(i);
                                }
                            });
                        });
                    });
                });
            }
        });
        if let Some(i) = remove {
            self.toasts.remove(i);
        }
    }
}

fn tab_icon(t: &Tab) -> (&'static str, Color32) {
    match &t.kind {
        TabKind::Doc(d) => icons::file_icon(&d.title()),
        TabKind::Settings => (icons::SETTINGS_GEAR, Color32::from_rgb(0x9c, 0xdc, 0xfe)),
        TabKind::Welcome => (icons::COFFEE, Color32::from_rgb(0xe8, 0xa1, 0x3c)),
        TabKind::Tools => (icons::TOOLS, Color32::from_rgb(0x89, 0xd1, 0x85)),
    }
}

pub fn primary_button(ui: &mut egui::Ui, theme: &Theme, label: &str, w: f32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(theme.c("button.foreground")))
            .fill(theme.c("button.background"))
            .min_size(Vec2::new(w, 28.0))
            .corner_radius(CornerRadius::same(3)),
    )
}

pub fn secondary_button(ui: &mut egui::Ui, theme: &Theme, label: &str, w: f32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(theme.c("button.secondaryForeground")))
            .fill(theme.c("button.secondaryBackground"))
            .min_size(Vec2::new(w, 28.0))
            .corner_radius(CornerRadius::same(3)),
    )
}

/// Invisible resize handles at the window edges (frameless window).
fn resize_borders(ctx: &egui::Context) {
    use egui::{CursorIcon, ResizeDirection as D};
    let r = ctx.screen_rect();
    let t = 5.0;
    let zones = [
        (Rect::from_min_max(r.min, Pos2::new(r.left() + t * 2.0, r.top() + t * 2.0)), D::NorthWest, CursorIcon::ResizeNorthWest),
        (Rect::from_min_max(Pos2::new(r.right() - t * 2.0, r.top()), Pos2::new(r.right(), r.top() + t * 2.0)), D::NorthEast, CursorIcon::ResizeNorthEast),
        (Rect::from_min_max(Pos2::new(r.left(), r.bottom() - t * 2.0), Pos2::new(r.left() + t * 2.0, r.bottom())), D::SouthWest, CursorIcon::ResizeSouthWest),
        (Rect::from_min_max(Pos2::new(r.right() - t * 2.0, r.bottom() - t * 2.0), r.max), D::SouthEast, CursorIcon::ResizeSouthEast),
        (Rect::from_min_max(r.min, Pos2::new(r.right(), r.top() + t)), D::North, CursorIcon::ResizeVertical),
        (Rect::from_min_max(Pos2::new(r.left(), r.bottom() - t), r.max), D::South, CursorIcon::ResizeVertical),
        (Rect::from_min_max(r.min, Pos2::new(r.left() + t, r.bottom())), D::West, CursorIcon::ResizeHorizontal),
        (Rect::from_min_max(Pos2::new(r.right() - t, r.top()), r.max), D::East, CursorIcon::ResizeHorizontal),
    ];
    egui::Area::new(Id::new("resize-borders")).order(egui::Order::Foreground).fixed_pos(r.min).interactable(true).show(ctx, |ui| {
        for (i, (zone, dir, cursor)) in zones.into_iter().enumerate() {
            let resp = ui.interact(zone, Id::new(("resize", i)), Sense::drag());
            if resp.hovered() || resp.dragged() {
                ctx.set_cursor_icon(cursor);
            }
            if resp.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
            }
        }
    });
}

#[allow(dead_code)]
fn _unused(_: &commands::Command) {}
