//! Newer workbench parts: floating shell panel, Designer side view, status line styles,
//! keyboard cheatsheet (overlay + separate window) and Ctrl+wheel zoom.

use crate::app::*;
use crate::java::Severity;
use crate::theme::{Theme, Tok};
use crate::ui::{icon_button, icon_font, TABS_H};
use crate::{commands, icons};
use egui::{Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use serde_json::json;

/// Smooth "ease out" curve for slide animations.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    lerp_color(a, b, t)
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// Lighten (amount > 0) or darken (amount < 0) a color a little.
pub fn shade(c: Color32, amount: f32) -> Color32 {
    let target = if amount >= 0.0 { Color32::WHITE } else { Color32::BLACK };
    lerp_color(c, target, amount.abs())
}

fn readable_on(bg: Color32) -> Color32 {
    let lum = 0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32;
    if lum > 140.0 { Color32::from_rgb(0x10, 0x14, 0x22) } else { Color32::from_rgb(0xf0, 0xf3, 0xff) }
}

/// Built-in editor keys that are not commands (shown in the cheatsheet).
const EDITOR_KEYS: &[(&str, &str)] = &[
    ("Ctrl+Z", "Undo"),
    ("Ctrl+Y", "Redo"),
    ("Ctrl+C / Ctrl+X / Ctrl+V", "Copy / Cut / Paste"),
    ("Ctrl+A", "Select all"),
    ("Ctrl+Space", "Trigger suggestions"),
    ("Tab / Enter", "Accept suggestion"),
    ("Alt+Click", "Add cursor"),
    ("Ctrl+Click", "Go to definition"),
    ("Ctrl+Wheel", "Zoom (editor / terminal / window under the mouse)"),
    ("Esc", "Close widget / suggestions"),
];

impl App {
    /// A program started with F5 in its own "Run:" terminal is still alive.
    /// (When programs run inside the user's shell, the shell shows that itself; Shift+F5 sends Ctrl+C.)
    pub fn program_running(&mut self) -> bool {
        self.run_term
            .and_then(|id| self.terminals.iter_mut().find(|t| t.id == id))
            .map(|t| t.title.starts_with("Run") && t.is_alive())
            .unwrap_or(false)
    }

    // ================================================================ Ctrl + mouse wheel zoom
    pub fn wheel_zoom(&mut self, ctx: &egui::Context) {
        if !self.settings.bool("editor.mouseWheelZoom") {
            return;
        }
        let (z, pos) = ctx.input(|i| (i.zoom_delta(), i.pointer.hover_pos()));
        if (z - 1.0).abs() < 1e-4 {
            return;
        }
        self.zoom_accum *= z;
        let mut steps = 0i64;
        while self.zoom_accum > 1.07 {
            self.zoom_accum /= 1.07;
            steps += 1;
        }
        while self.zoom_accum < 1.0 / 1.07 {
            self.zoom_accum *= 1.07;
            steps -= 1;
        }
        if steps == 0 {
            return;
        }
        let Some(p) = pos else { return };
        if self.panel_visible && self.term_rect.contains(p) {
            let v = (self.settings.int("terminal.integrated.fontSize") + steps).clamp(6, 48);
            self.settings.set("terminal.integrated.fontSize", json!(v));
        } else if self.editor_rect.contains(p) {
            let v = (self.settings.int("editor.fontSize") + steps).clamp(6, 72);
            self.settings.set("editor.fontSize", json!(v));
            if let Some(d) = self.active_doc_mut() {
                d.galley_cache = None;
            }
        } else {
            let v = ((self.settings.float("window.zoomLevel") + steps as f64 * 0.1) * 10.0).round() / 10.0;
            self.settings.set("window.zoomLevel", json!(v.clamp(0.5, 3.0)));
        }
    }

    // ================================================================ focus mode exit
    /// Small floating pill in the top right corner of the editor to leave focus mode.
    pub fn focus_exit_button(&mut self, ctx: &egui::Context, theme: &Theme) {
        let key = self.kb.label("workbench.action.toggleFocusMode").unwrap_or_default();
        let text = if key.is_empty() { "Exit focus".to_string() } else { format!("Exit focus   {key}") };
        let font = FontId::proportional(12.0);
        let g = ctx.fonts(|f| f.layout_no_wrap(text, font, theme.c("foreground")));
        let size = Vec2::new(g.size().x + 40.0, 26.0);
        let r = Rect::from_min_size(Pos2::new(self.editor_rect.right() - size.x - 14.0, self.editor_rect.top() + 10.0), size);
        let near = ctx.input(|i| i.pointer.hover_pos()).map(|p| r.expand(60.0).contains(p)).unwrap_or(false);
        egui::Area::new(Id::new("focus-exit")).order(egui::Order::Middle).fixed_pos(r.min).show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
            let vis = ui.ctx().animate_bool(resp.id.with("near"), near || resp.hovered());
            ui.multiply_opacity(0.35 + 0.65 * vis);
            let bg = mix(theme.c("editorWidget.background"), theme.c("toolbar.hoverBackground"), hov);
            ui.painter().rect_filled(rect, CornerRadius::same(13), bg);
            ui.painter().rect_stroke(rect, CornerRadius::same(13), Stroke::new(1.0, theme.c("widget.border")), egui::StrokeKind::Inside);
            ui.painter().text(Pos2::new(rect.left() + 16.0, rect.center().y), Align2::CENTER_CENTER, icons::EYE, icon_font(14.0), theme.c("focusBorder"));
            ui.painter().galley(Pos2::new(rect.left() + 28.0, rect.center().y - g.size().y / 2.0), g, theme.c("foreground"));
            if resp.on_hover_text("Leave focus mode").clicked() {
                self.pending_cmds.push("workbench.action.toggleFocusMode".into());
            }
        });
    }

    // ================================================================ floating shell panel
    /// The terminal is a single, floating, translucent sheet over the bottom of the editor.
    pub fn shell_overlay(&mut self, ctx: &egui::Context, theme: &Theme, t: f32) {
        let area = self.editor_rect;
        if area.width() < 120.0 || area.height() < 120.0 {
            return;
        }
        self.panel_tab = PanelTab::Terminal;
        let margin = 8.0;
        let right = self.panel_right;
        let max_h = (area.height() - TABS_H - margin * 2.0).max(120.0);
        let max_w = (area.width() - margin * 2.0).max(240.0);
        let h = if self.panel_max { max_h } else { self.panel_h.clamp(120.0, max_h) };
        let w = if self.panel_max { max_w } else { self.panel_w.clamp(240.0, (max_w - 160.0).max(240.0)) };
        let full = if right {
            Rect::from_min_max(Pos2::new(area.right() - margin - w, area.top() + TABS_H + margin), Pos2::new(area.right() - margin, area.bottom() - margin))
        } else {
            Rect::from_min_max(Pos2::new(area.left() + margin, area.bottom() - margin - h), Pos2::new(area.right() - margin, area.bottom() - margin))
        };
        let e = ease_out(t);
        let rect = if right { full.translate(Vec2::new((1.0 - e) * (w * 0.4 + margin), 0.0)) } else { full.translate(Vec2::new(0.0, (1.0 - e) * (h * 0.4 + margin))) };
        self.term_rect = full;
        let mut new_w: Option<f32> = None;
        let mut dock: Option<bool> = None;

        let opacity = self.settings.float("terminal.integrated.opacity").clamp(0.3, 1.0) as f32;
        let frosted = self.settings.bool("terminal.integrated.frosted");
        let radius = CornerRadius::same(10);
        let mut new_h: Option<f32> = None;
        let mut actions: Vec<&'static str> = Vec::new();
        let mut select: Option<usize> = None;
        let mut clicked_inside = false;

        egui::Area::new(Id::new("shell-overlay")).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).show(ctx, |ui| {
            ui.set_clip_rect(area);
            ui.set_min_size(rect.size());
            ui.multiply_opacity(e);
            let painter = ui.painter().clone();
            // soft shadow + glass layers
            painter.add(egui::epaint::Shadow { offset: [0, 6], blur: 26, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(rect, radius));
            if frosted {
                // "frosted": wash out what is behind before tinting, so code below reads as a blur
                painter.rect_filled(rect, radius, theme.c("editor.background").gamma_multiply(0.55));
                painter.rect_filled(rect, radius, Color32::from_white_alpha(6));
            }
            painter.rect_filled(rect, radius, theme.c("terminal.background").gamma_multiply(opacity));
            // flat border, no extra highlight line on top
            painter.rect_stroke(rect, radius, Stroke::new(1.0, theme.c("panel.border").gamma_multiply(0.9)), egui::StrokeKind::Inside);

            // resize handle: top edge (bottom dock) or left edge (right dock)
            if right {
                let grip = Rect::from_min_max(Pos2::new(rect.left() - 3.0, rect.top() + 12.0), Pos2::new(rect.left() + 4.0, rect.bottom() - 12.0));
                let gr = ui.interact(grip, Id::new("shell-resize-w"), Sense::drag());
                if gr.hovered() || gr.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    painter.vline(rect.left() + 0.5, grip.y_range(), Stroke::new(2.0, theme.c("focusBorder")));
                }
                if gr.dragged() {
                    new_w = Some((w - gr.drag_delta().x).clamp(240.0, (max_w - 160.0).max(240.0)));
                }
            } else {
                let grip = Rect::from_min_max(Pos2::new(rect.left() + 12.0, rect.top() - 3.0), Pos2::new(rect.right() - 12.0, rect.top() + 4.0));
                let gr = ui.interact(grip, Id::new("shell-resize"), Sense::drag());
                if gr.hovered() || gr.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
                    painter.hline(grip.x_range(), rect.top() + 0.5, Stroke::new(2.0, theme.c("focusBorder")));
                }
                if gr.dragged() {
                    new_h = Some((h - gr.drag_delta().y).clamp(120.0, max_h));
                }
            }

            // header
            let head = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 30.0));
            let mut hu = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(Vec2::new(10.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
            hu.spacing_mut().item_spacing.x = 4.0;
            hu.style_mut().interaction.selectable_labels = false;
            hu.label(RichText::new(icons::TERMINAL).font(icon_font(14.0)).color(theme.c("panelTitle.activeForeground")));
            if self.terminals.len() <= 1 {
                let title = self.terminals.first().map(|t| t.title.clone()).unwrap_or_else(|| "Shell".into());
                hu.label(RichText::new(title).size(12.0).color(theme.c("panelTitle.activeForeground")));
            } else {
                for (i, term) in self.terminals.iter().enumerate() {
                    let active = i == self.active_term;
                    let g = hu.painter().layout_no_wrap(format!("{} {}", i + 1, term.title), FontId::proportional(11.5), Color32::WHITE);
                    let (r, resp) = hu.allocate_exact_size(Vec2::new(g.size().x + 18.0, 20.0), Sense::click());
                    let hov = hu.ctx().animate_bool(resp.id, resp.hovered());
                    let bg = if active { theme.c("focusBorder").gamma_multiply(0.35) } else { Color32::from_white_alpha((14.0 * hov) as u8) };
                    hu.painter().rect_filled(r, CornerRadius::same(10), bg);
                    let fg = if active { theme.c("panelTitle.activeForeground") } else { theme.c("panelTitle.inactiveForeground") };
                    hu.painter().galley(Pos2::new(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, fg);
                    if resp.on_hover_text("Switch shell (Alt+PageUp/PageDown)").clicked() {
                        select = Some(i);
                    }
                }
            }
            let tabs_end = hu.cursor().min.x;
            let buttons = hu.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if icon_button(ui, theme, icons::CLOSE, "Hide (Ctrl+J)", 14.0).clicked() {
                    actions.push("hide");
                }
                let mx = if self.panel_max { icons::CHEVRON_DOWN } else { "\u{eab7}" };
                if icon_button(ui, theme, mx, "Maximize / Restore (Alt+M)", 14.0).clicked() {
                    actions.push("max");
                }
                if icon_button(ui, theme, icons::TRASH, "Kill Shell (Alt+Shift+X)", 14.0).clicked() {
                    actions.push("kill");
                }
                if icon_button(ui, theme, icons::CLEAR_ALL, "Clear (Alt+Shift+C)", 14.0).clicked() {
                    actions.push("clear");
                }
                if icon_button(ui, theme, icons::ADD, "Another Shell (Alt+Shift+T)", 14.0).clicked() {
                    actions.push("new");
                }
                ui.min_rect()
            }).inner;
            // drag the header to dock the shell at the right or at the bottom
            // only the free part of the header: the tabs and buttons must stay clickable
            let grab_left = if self.terminals.len() <= 1 { head.left() + 4.0 } else { tabs_end + 4.0 };
            let grab = Rect::from_min_max(Pos2::new(grab_left, head.top() + 4.0), Pos2::new((buttons.left() - 4.0).max(grab_left), head.bottom() - 4.0));
            let mv = ui.interact(grab, Id::new("shell-move"), Sense::drag());
            if mv.hovered() && !mv.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
            if mv.dragged() || mv.drag_stopped() {
                if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                    let to_right = p.x > area.left() + area.width() * 0.6;
                    let target = if to_right {
                        Rect::from_min_max(Pos2::new(area.right() - margin - w, area.top() + TABS_H + margin), Pos2::new(area.right() - margin, area.bottom() - margin))
                    } else {
                        Rect::from_min_max(Pos2::new(area.left() + margin, area.bottom() - margin - h), Pos2::new(area.right() - margin, area.bottom() - margin))
                    };
                    if mv.dragged() {
                        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                        let fp = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("shell-dock-preview")));
                        fp.rect_filled(target, radius, theme.c("focusBorder").gamma_multiply(0.12));
                        fp.rect_stroke(target, radius, Stroke::new(2.0, theme.c("focusBorder")), egui::StrokeKind::Inside);
                        fp.text(target.center(), Align2::CENTER_CENTER, if to_right { "Dock right" } else { "Dock bottom" }, FontId::proportional(14.0), theme.c("focusBorder"));
                    } else {
                        dock = Some(to_right);
                    }
                }
            }

            // body
            let body = Rect::from_min_max(Pos2::new(rect.left() + 6.0, head.bottom()), Pos2::new(rect.right() - 6.0, rect.bottom() - 6.0));
            if self.terminals.is_empty() {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink(14.0)));
                if c.link(RichText::new("Start a shell").color(theme.c("textLink.foreground"))).clicked() {
                    actions.push("new");
                }
                return;
            }
            let fs = self.settings.int("terminal.integrated.fontSize") as f32;
            let cos = self.settings.bool("terminal.integrated.copyOnSelection");
            let idx = self.active_term.min(self.terminals.len() - 1);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
            let r = self.terminals[idx].ui(&mut child, theme, fs, self.term_focus, cos, 0.0);
            if r.clicked() || r.drag_started() || r.secondary_clicked() {
                clicked_inside = true;
            }
        });

        if let Some(h) = new_h {
            self.panel_h = h;
            self.panel_max = false;
        }
        if let Some(w) = new_w {
            self.panel_w = w;
            self.panel_max = false;
        }
        if let Some(r) = dock {
            if r != self.panel_right {
                self.panel_right = r;
                self.panel_max = false;
            }
            self.term_focus = true;
        }
        if let Some(i) = select {
            self.active_term = i;
            self.term_focus = true;
        }
        if clicked_inside {
            self.term_focus = true;
            self.editor_focused = false;
        } else if ctx.input(|i| i.pointer.any_pressed()) && !ctx.input(|i| i.pointer.interact_pos().map(|p| rect.contains(p)).unwrap_or(false)) {
            self.term_focus = false;
        }
        for a in actions {
            match a {
                "hide" => {
                    self.panel_visible = false;
                    self.term_focus = false;
                    if let Some(d) = self.active_doc_mut() {
                        d.focus = true;
                    }
                }
                "max" => self.panel_max = !self.panel_max,
                "kill" => self.pending_cmds.push("workbench.action.terminal.kill".into()),
                "clear" => self.pending_cmds.push("workbench.action.terminal.clear".into()),
                "new" => self.pending_cmds.push("workbench.action.terminal.new".into()),
                _ => {}
            }
        }
    }

    // ================================================================ status line styles
    pub fn status_mode(&self) -> (&'static str, Color32) {
        let th = &self.theme;
        if self.palette.open {
            ("COMMAND", th.ansi(1))
        } else if self.term_focus && self.panel_visible {
            ("TERMINAL", th.ansi(3))
        } else if self.editor_focused && self.active_doc().map(|d| d.sel.0 != d.sel.1).unwrap_or(false) {
            ("VISUAL", th.ansi(5))
        } else if self.editor_focused {
            ("INSERT", th.ansi(2))
        } else {
            ("NORMAL", th.ansi(4))
        }
    }

    /// lualine-like status line with powerline separators.
    pub fn status_nvim(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let rect = ui.max_rect();
        let base = shade(theme.c("editor.background"), -0.3);
        ui.painter().rect_filled(rect, 0.0, base);
        let mid = shade(theme.c("editor.background"), 0.14);
        let fg = theme.c("editor.foreground");
        let dim = theme.c("descriptionForeground");
        let (mode, mcol) = self.status_mode();
        let mfg = readable_on(mcol);
        let h = rect.height();
        // everything scales with the bar height (which follows the UI font size)
        let fsz = (h * 0.47).clamp(10.0, 16.0);
        let font = FontId::proportional(fsz);
        let bold = FontId::new(fsz, crate::fonts::bold());
        let pad = (h * 0.45).round();
        // hover: an inset, rounded highlight that fits the segment's own color
        let hover_fill = move |ui: &egui::Ui, r: Rect, bg: Color32, hov: f32| {
            if hov <= 0.0 {
                return;
            }
            let under = if bg == Color32::TRANSPARENT { base } else { bg };
            let lum = 0.299 * under.r() as f32 + 0.587 * under.g() as f32 + 0.114 * under.b() as f32;
            let c = if lum > 140.0 { shade(under, -0.16) } else { shade(under, 0.16) };
            let inset = r.shrink2(Vec2::new((pad * 0.3).max(3.0), (h * 0.14).max(2.0)));
            ui.painter().rect_filled(inset, CornerRadius::same((h * 0.25) as u8), c.gamma_multiply(hov));
        };
        let tri = |p: &egui::Painter, x: f32, col: Color32, right: bool| {
            // filled powerline arrow: right=true points right (left side segments)
            let pts = if right {
                vec![Pos2::new(x, rect.top()), Pos2::new(x + h * 0.5, rect.center().y), Pos2::new(x, rect.bottom())]
            } else {
                vec![Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom()), Pos2::new(x - h * 0.5, rect.center().y)]
            };
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
        };
        let painter = ui.painter().clone();
        let seg = |ui: &mut egui::Ui, x: &mut f32, text: String, f: &FontId, bg: Color32, col: Color32, id: &str| -> egui::Response {
            let g = ui.painter().layout_no_wrap(text, f.clone(), col);
            let r = Rect::from_min_size(Pos2::new(*x, rect.top()), Vec2::new(g.size().x + pad * 2.0, h));
            if bg != Color32::TRANSPARENT {
                ui.painter().rect_filled(r, 0.0, bg);
            }
            let resp = ui.interact(r, Id::new(("nvim-seg", id)), Sense::click());
            let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
            hover_fill(ui, r, bg, hov);
            ui.painter().galley(Pos2::new(r.left() + pad, r.center().y - g.size().y / 2.0), g, col);
            *x = r.right();
            resp
        };

        // ---- left: mode | file | diagnostics
        let mut x = rect.left();
        if seg(ui, &mut x, format!("{} {}", icons::COFFEE, mode), &bold, mcol, mfg, "mode").on_hover_text("Command Palette").clicked() {
            self.pending_cmds.push("workbench.action.showCommands".into());
        }
        tri(&painter, x, mcol, true);
        painter.rect_filled(Rect::from_min_max(Pos2::new(x, rect.top()), Pos2::new(x + h * 0.5, rect.bottom())), 0.0, mid);
        tri(&painter, x, mcol, true);
        x += h * 0.5 - 6.0;
        let file = self.tabs.get(self.active).map(|t| {
            let dirty = t.doc().map(|d| d.dirty).unwrap_or(false);
            format!("{}{}", t.title(), if dirty { " [+]" } else { "" })
        });
        let file = file.unwrap_or_else(|| "[No Name]".into());
        let (ic, icol) = icons::file_icon(&file);
        let fr = seg(ui, &mut x, format!("{ic} {file}"), &font, mid, fg, "file");
        let _ = icol;
        if fr.on_hover_text("Go to File").clicked() {
            self.pending_cmds.push("workbench.action.quickOpen".into());
        }
        tri(&painter, x, mid, true);
        x += h * 0.5;
        let errors: usize = self.problems.values().flatten().filter(|d| d.severity == Severity::Error).count();
        let warns: usize = self.problems.values().flatten().filter(|d| d.severity != Severity::Error).count();
        let diag = format!("{} {}  {} {}", icons::ERROR, errors, icons::WARNING, warns);
        let dcol = if errors > 0 { theme.c("editorError.foreground") } else if warns > 0 { theme.c("editorWarning.foreground") } else { dim };
        if seg(ui, &mut x, diag, &font, Color32::TRANSPARENT, dcol, "diag").on_hover_text("Problems").clicked() {
            self.pending_cmds.push("workbench.actions.view.problems".into());
        }
        let running = self.program_running();
        if running && seg(ui, &mut x, format!("{} running", icons::DEBUG_STOP), &font, Color32::TRANSPARENT, theme.ansi(3), "run").on_hover_text("Stop (Alt+X)").clicked() {
            self.pending_cmds.push("java.stop".into());
        }
        if let Some(p) = self.kb.pending_label.clone() {
            seg(ui, &mut x, p, &font, Color32::TRANSPARENT, theme.ansi(3), "chord");
        }
        if let Some(s) = self.status_extra.clone() {
            seg(ui, &mut x, s, &font, Color32::TRANSPARENT, dim, "extra");
        }

        // ---- right: filetype | enc/eol | percent | position  (laid out right to left)
        let doc_info = self.tabs.get(self.active).and_then(|t| t.doc()).map(|d| {
            let (l, c) = d.line_col(d.sel.1);
            let total = d.text.matches('\n').count() + 1;
            (d.lang.name.to_lowercase(), d.eol_label().to_lowercase(), l, c, total)
        });
        let mut rx = rect.right();
        let rseg = |ui: &mut egui::Ui, rx: &mut f32, text: String, f: &FontId, bg: Color32, col: Color32, id: &str| -> egui::Response {
            let g = ui.painter().layout_no_wrap(text, f.clone(), col);
            let r = Rect::from_min_max(Pos2::new(*rx - g.size().x - pad * 2.0, rect.top()), Pos2::new(*rx, rect.bottom()));
            if bg != Color32::TRANSPARENT {
                ui.painter().rect_filled(r, 0.0, bg);
            }
            let resp = ui.interact(r, Id::new(("nvim-rseg", id)), Sense::click());
            let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
            hover_fill(ui, r, bg, hov);
            ui.painter().galley(Pos2::new(r.left() + pad, r.center().y - g.size().y / 2.0), g, col);
            *rx = r.left();
            resp
        };
        if let Some((lang, eol, l, c, total)) = doc_info {
            if rseg(ui, &mut rx, format!("{}:{}", l + 1, c + 1), &bold, mcol, mfg, "pos").on_hover_text("Go to Line").clicked() {
                self.pending_cmds.push("workbench.action.gotoLine".into());
            }
            tri(&painter, rx, mcol, false);
            rx -= h * 0.5;
            let pct = if l == 0 { "Top".to_string() } else if l + 1 >= total { "Bot".to_string() } else { format!("{}%", (l + 1) * 100 / total) };
            let pr = Rect::from_min_max(Pos2::new(rx - 60.0, rect.top()), Pos2::new(rx + h * 0.5, rect.bottom()));
            let _ = pr;
            painter.rect_filled(Rect::from_min_max(Pos2::new(rx - 4.0, rect.top()), Pos2::new(rx + h * 0.5, rect.bottom())), 0.0, mid);
            tri(&painter, rx + h * 0.5, mcol, false);
            rseg(ui, &mut rx, pct, &font, mid, fg, "pct");
            tri(&painter, rx, mid, false);
            rx -= h * 0.5;
            rseg(ui, &mut rx, format!("utf-8 | {eol}"), &font, Color32::TRANSPARENT, dim, "enc");
            if rseg(ui, &mut rx, lang, &font, Color32::TRANSPARENT, dim, "lang").on_hover_text("Change Language Mode").clicked() {
                self.pending_cmds.push("editor.action.changeLanguageMode".into());
            }
        }
        if let Some(v) = self.jdk_version.clone() {
            if rseg(ui, &mut rx, format!("{} {v}", icons::COFFEE), &font, Color32::TRANSPARENT, dim, "jdk").clicked() {
                self.pending_cmds.push("java.showJdk".into());
            }
        }
    }

    /// Text-only status line, blends into the editor.
    pub fn status_minimal(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, theme.c("editor.background"));
        ui.painter().hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, theme.c("editorGroupHeader.tabsBorder")));
        let dim = theme.c("descriptionForeground");
        let font = FontId::proportional(11.5);
        let errors: usize = self.problems.values().flatten().filter(|d| d.severity == Severity::Error).count();
        let warns: usize = self.problems.values().flatten().filter(|d| d.severity != Severity::Error).count();
        let left = self
            .tabs
            .get(self.active)
            .map(|t| format!("{}{}", t.title(), if t.doc().map(|d| d.dirty).unwrap_or(false) { "  ●" } else { "" }))
            .unwrap_or_default();
        ui.painter().text(Pos2::new(rect.left() + 14.0, rect.center().y), Align2::LEFT_CENTER, left, font.clone(), dim);
        let mut right: Vec<String> = Vec::new();
        if let Some(p) = self.kb.pending_label.clone() {
            right.push(p);
        }
        if errors + warns > 0 {
            right.push(format!("{errors} errors, {warns} warnings"));
        }
        if let Some(d) = self.tabs.get(self.active).and_then(|t| t.doc()) {
            let (l, c) = d.line_col(d.sel.1);
            right.push(d.lang.name.to_string());
            right.push(format!("{}:{}", l + 1, c + 1));
        }
        let r = ui.interact(rect, Id::new("minimal-status"), Sense::click());
        if r.on_hover_text("Click: Problems").clicked() {
            self.pending_cmds.push("workbench.actions.view.problems".into());
        }
        ui.painter().text(Pos2::new(rect.right() - 14.0, rect.center().y), Align2::RIGHT_CENTER, right.join("   ·   "), font, dim);
    }

    // ================================================================ Designer side view
    pub fn designer_view(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        self.designer.budget = 4;
        let desc = theme.c("descriptionForeground");
        let fg = theme.c("sideBar.foreground");
        egui::ScrollArea::vertical().id_salt("designer").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 16, right: 14, top: 4, bottom: 16 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                let w = ui.available_width();
                let heading = |ui: &mut egui::Ui, t: &str| {
                    ui.add_space(10.0);
                    ui.label(RichText::new(t).size(11.0).color(desc).strong());
                };

                // ---------------- themes
                heading(ui, "COLOR THEME");
                let cur = self.settings.str("workbench.colorTheme");
                let cards: Vec<(String, [Color32; 5], bool)> = self
                    .themes
                    .iter()
                    .map(|t| {
                        let cols = [t.c("editor.background"), t.c("sideBar.background"), t.c("activityBarBadge.background"), t.tok(Tok::Keyword).color, t.tok(Tok::String).color];
                        (t.name.clone(), cols, t.name == cur)
                    })
                    .collect();
                let mut pick: Option<String> = None;
                let card_w = ((w - 6.0) / 2.0).floor().max(90.0);
                for row in cards.chunks(2) {
                    ui.horizontal(|ui| {
                        for (name, cols, active) in row {
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(card_w, 54.0), Sense::click());
                            let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
                            ui.painter().rect_filled(r, CornerRadius::same(6), cols[0]);
                            // fake mini editor: sidebar strip + code lines in keyword/string colors
                            let side = Rect::from_min_size(r.min, Vec2::new(14.0, r.height()));
                            ui.painter().rect_filled(side, CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 }, cols[1]);
                            for (i, (cw, c)) in [(22.0, cols[3]), (38.0, cols[4]), (28.0, cols[3])].iter().enumerate() {
                                let y = r.top() + 9.0 + i as f32 * 7.0;
                                ui.painter().rect_filled(Rect::from_min_size(Pos2::new(r.left() + 22.0, y), Vec2::new(*cw, 3.0)), CornerRadius::same(1), *c);
                            }
                            ui.painter().circle_filled(Pos2::new(r.right() - 12.0, r.top() + 12.0), 4.0, cols[2]);
                            let label_bg = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - 20.0), r.max);
                            ui.painter().rect_filled(label_bg, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, Color32::from_black_alpha(90));
                            ui.painter().text(Pos2::new(r.left() + 8.0, label_bg.center().y), Align2::LEFT_CENTER, name, FontId::proportional(11.0), Color32::from_gray(235));
                            let border = if *active { theme.c("focusBorder") } else { lerp_color(Color32::from_white_alpha(20), theme.c("focusBorder").gamma_multiply(0.7), hov) };
                            ui.painter().rect_stroke(r, CornerRadius::same(6), Stroke::new(if *active { 2.0 } else { 1.0 }, border), egui::StrokeKind::Inside);
                            if resp.on_hover_text(format!("Apply {name}")).clicked() {
                                pick = Some(name.clone());
                            }
                        }
                    });
                }
                if let Some(n) = pick {
                    self.settings.set("workbench.colorTheme", json!(n));
                }
                ui.horizontal(|ui| {
                    if ui.button(format!("{} Prev", icons::CHEVRON_LEFT)).on_hover_text(self.kb.label("workbench.action.previousTheme").unwrap_or_default()).clicked() {
                        self.pending_cmds.push("workbench.action.previousTheme".into());
                    }
                    if ui.button(format!("Next {}", icons::CHEVRON_RIGHT)).on_hover_text(self.kb.label("workbench.action.nextTheme").unwrap_or_default()).clicked() {
                        self.pending_cmds.push("workbench.action.nextTheme".into());
                    }
                    if ui.button("Preview list...").clicked() {
                        self.pending_cmds.push("workbench.action.selectTheme".into());
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button(format!("{} Make my own", icons::EDIT)).on_hover_text("Copy the current theme into the themes folder").clicked() {
                        self.pending_cmds.push("workbench.action.createThemeFromCurrent".into());
                    }
                    if ui.button(format!("{} Folder", icons::FOLDER_OPENED)).clicked() {
                        self.pending_cmds.push("workbench.action.openThemesFolder".into());
                    }
                });

                // ---------------- icons
                heading(ui, "ICONS");
                let mut it = self.settings.str("workbench.iconTheme");
                let before = it.clone();
                ui.horizontal(|ui| {
                    ui.radio_value(&mut it, "colored".to_string(), "Colored");
                    ui.radio_value(&mut it, "monochrome".to_string(), "Mono");
                    ui.radio_value(&mut it, "none".to_string(), "None");
                });
                if it != before {
                    self.settings.set("workbench.iconTheme", json!(it));
                }
                ui.horizontal(|ui| {
                    for n in ["Main.java", "pom.xml", "README.md", "app.json", "script.py", "index.html"] {
                        let (ic, col) = icons::file_icon(n);
                        ui.label(RichText::new(ic).font(icon_font(17.0)).color(col)).on_hover_text(n);
                    }
                });
                let mut show_tab_icons = self.settings.bool("workbench.editor.showIcons");
                if ui.checkbox(&mut show_tab_icons, RichText::new("Icons in editor tabs").color(fg)).changed() {
                    self.settings.set("workbench.editor.showIcons", json!(show_tab_icons));
                }

                // ---------------- fonts
                heading(ui, "FONTS");
                self.font_picker(ui, theme, "Interface font", "workbench.uiFontFamily", false);
                self.font_picker(ui, theme, "Code font", "editor.fontFamily", true);
                self.setting_slider(ui, "UI size", "workbench.uiFontSize", 9.0..=24.0, 1.0, false);
                self.setting_slider(ui, "Editor size", "editor.fontSize", 6.0..=40.0, 1.0, true);
                self.setting_slider(ui, "Line height", "editor.lineHeight", 1.0..=2.4, 0.05, true);
                self.setting_slider(ui, "Terminal size", "terminal.integrated.fontSize", 6.0..=32.0, 1.0, true);
                self.setting_slider(ui, "UI text offset", "workbench.uiFontOffset", -0.4..=0.4, 0.02, false)
                    .on_hover_text("Moves the UI text up/down inside buttons and labels. Fixes fonts that look like they float.");
                self.setting_slider(ui, "Window zoom", "window.zoomLevel", 0.5..=3.0, 0.1, false);
                ui.label(RichText::new("Tip: Ctrl + mouse wheel zooms whatever is under the mouse.").size(11.0).color(desc));

                // ---------------- status line
                heading(ui, "STATUS LINE");
                let mut st = self.settings.str("workbench.statusBar.style");
                let before = st.clone();
                ui.horizontal(|ui| {
                    ui.radio_value(&mut st, "vscode".to_string(), "Classic");
                    ui.radio_value(&mut st, "nvim".to_string(), "Neovim");
                    ui.radio_value(&mut st, "minimal".to_string(), "Minimal");
                });
                if st != before {
                    self.settings.set("workbench.statusBar.style", json!(st));
                    self.settings.set("workbench.statusBar.visible", json!(true));
                }
                ui.label(RichText::new(format!("Cycle: {}", self.kb.label("workbench.action.cycleStatusBarStyle").unwrap_or_default())).size(11.0).color(desc));

                // ---------------- animations
                heading(ui, "ANIMATIONS");
                let mut an = self.settings.str("workbench.animations");
                let before = an.clone();
                ui.horizontal(|ui| {
                    ui.radio_value(&mut an, "smooth".to_string(), "Smooth");
                    ui.radio_value(&mut an, "subtle".to_string(), "Subtle");
                    ui.radio_value(&mut an, "off".to_string(), "Off");
                });
                if an != before {
                    self.settings.set("workbench.animations", json!(an));
                }
                self.setting_slider(ui, "Duration", "workbench.animationSpeed", 0.25..=3.0, 0.05, true).on_hover_text("Multiplier for all animation durations (1 = default)");
                let mut sc = self.settings.bool("editor.smoothCaret");
                if ui.checkbox(&mut sc, RichText::new("Smooth cursor movement").color(fg)).changed() {
                    self.settings.set("editor.smoothCaret", json!(sc));
                }

                // ---------------- shell
                heading(ui, "SHELL");
                self.setting_slider(ui, "Opacity", "terminal.integrated.opacity", 0.3..=1.0, 0.01, true);
                let mut fr = self.settings.bool("terminal.integrated.frosted");
                if ui.checkbox(&mut fr, RichText::new("Frosted glass").color(fg)).changed() {
                    self.settings.set("terminal.integrated.frosted", json!(fr));
                }
                let mut ris = self.settings.bool("terminal.integrated.runInShell");
                if ui.checkbox(&mut ris, RichText::new("Run programs in my shell").color(fg)).on_hover_text("F5 types the run command into your shell instead of opening a separate run terminal").changed() {
                    self.settings.set("terminal.integrated.runInShell", json!(ris));
                }

                // ---------------- focus mode
                heading(ui, "FOCUS MODE");
                let key = self.kb.label("workbench.action.toggleFocusMode").unwrap_or_else(|| "no shortcut".into());
                let label = if self.focus_mode { format!("{}  Leave focus mode  ({key})", icons::EYE) } else { format!("{}  Enter focus mode  ({key})", icons::EYE) };
                if crate::ui::primary_button(ui, theme, &label, ui.available_width()).clicked() {
                    self.pending_cmds.push("workbench.action.toggleFocusMode".into());
                }
                for (k, l) in [
                    ("workbench.focusMode.hideActivityBar", "Hide activity bar"),
                    ("workbench.focusMode.hideTabs", "Hide tabs + breadcrumbs"),
                    ("workbench.focusMode.hideStatusBar", "Hide status line"),
                    ("workbench.focusMode.centerLayout", "Center the code"),
                ] {
                    let mut v = self.settings.bool(k);
                    if ui.checkbox(&mut v, RichText::new(l).color(fg)).changed() {
                        self.settings.set(k, json!(v));
                    }
                }
                self.setting_slider(ui, "Max width", "workbench.focusMode.maxWidth", 500.0..=2000.0, 20.0, true);
                if ui.link(RichText::new("Change the shortcut (keybindings.json)").color(theme.c("textLink.foreground"))).clicked() {
                    self.pending_cmds.push("workbench.action.openGlobalKeybindings".into());
                }

                // ---------------- layout
                heading(ui, "LAYOUT");
                let mut right = self.settings.str("workbench.sideBar.location") == "right";
                if ui.checkbox(&mut right, RichText::new("Side bar on the right").color(fg)).changed() {
                    self.settings.set("workbench.sideBar.location", json!(if right { "right" } else { "left" }));
                }
                let mut mm = self.settings.bool("editor.minimap.enabled");
                if ui.checkbox(&mut mm, RichText::new("Minimap").color(fg)).changed() {
                    self.settings.set("editor.minimap.enabled", json!(mm));
                }
                let mut bc = self.settings.bool("workbench.editor.breadcrumbs");
                if ui.checkbox(&mut bc, RichText::new("Breadcrumbs").color(fg)).changed() {
                    self.settings.set("workbench.editor.breadcrumbs", json!(bc));
                }
                ui.add_space(8.0);
                if ui.link(RichText::new("All settings...").color(theme.c("textLink.foreground"))).clicked() {
                    self.pending_cmds.push("workbench.action.openSettings".into());
                }
            });
        });
    }

    /// A rendered preview texture (cached). Renders at most a few new ones per frame.
    fn font_tex(&mut self, ctx: &egui::Context, key: String, path: &std::path::Path, index: u32, text: &str, px: f32) -> Option<egui::TextureHandle> {
        if let Some(t) = self.designer.previews.get(&key) {
            return t.clone();
        }
        if self.designer.budget == 0 {
            ctx.request_repaint();
            return None;
        }
        self.designer.budget -= 1;
        let ppp = ctx.pixels_per_point();
        let tex = crate::fonts::render_preview(path, index, text, px * ppp).map(|img| ctx.load_texture(format!("fontprev-{key}"), img, egui::TextureOptions::LINEAR));
        self.designer.previews.insert(key, tex.clone());
        tex
    }

    /// Font picker: shows the current font in its own typeface, opens a searchable list of all
    /// installed families where every name is drawn in its font.
    fn font_picker(&mut self, ui: &mut egui::Ui, theme: &Theme, label: &str, key: &str, mono_default: bool) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let cur_full = self.settings.str(key);
        let cur = cur_full.split(',').next().unwrap_or("").trim().to_string();
        let open = self.designer.font_open.as_deref() == Some(key);
        let index = crate::fonts::index_ready();
        if index.is_none() {
            crate::fonts::warm_index_once();
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        let entry = |fam: &str| index.and_then(|ix| ix.iter().find(|e| e.family.eq_ignore_ascii_case(fam)).cloned());

        ui.label(RichText::new(label).size(12.0).color(theme.c("sideBar.foreground")));
        // ---- the field
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
        let hov = ctx.animate_bool(resp.id, resp.hovered() || open);
        ui.painter().rect_filled(r, CornerRadius::same(6), mix(theme.c("input.background"), theme.c("list.hoverBackground"), hov * 0.6));
        let border = if open { theme.c("focusBorder") } else { mix(theme.c("widget.border"), theme.c("focusBorder"), hov * 0.5) };
        ui.painter().rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, border), egui::StrokeKind::Inside);
        let fg = theme.c("foreground");
        let mut drawn = false;
        if let Some(e) = entry(&cur) {
            if let Some(t) = self.font_tex(&ctx, format!("name:{}", e.family), &e.path, e.index, &e.family, 17.0) {
                let sz = t.size_vec2() / ppp;
                let sz = if sz.x > r.width() - 40.0 { sz * ((r.width() - 40.0) / sz.x) } else { sz };
                ui.painter().image(t.id(), Rect::from_min_size(Pos2::new(r.left() + 10.0, r.center().y - sz.y / 2.0), sz), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), fg);
                drawn = true;
            }
        }
        if !drawn {
            ui.painter().text(Pos2::new(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, &cur, FontId::proportional(14.0), fg);
        }
        let chev = if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
        ui.painter().text(Pos2::new(r.right() - 16.0, r.center().y), Align2::CENTER_CENTER, chev, icon_font(14.0), theme.c("icon.foreground"));
        if resp.on_hover_text(&cur_full).clicked() {
            if open {
                self.designer.font_open = None;
            } else {
                self.designer.font_open = Some(key.to_string());
                self.designer.font_query.clear();
                self.designer.font_mono_only = mono_default;
                self.designer.font_focus = true;
            }
        }
        // sample line in the current font
        if !open {
            if let Some(e) = entry(&cur) {
                let sample = if mono_default { "for (int i = 0; i < 10; i++) {} // 0O 1lI" } else { "The quick brown fox jumps over 123" };
                if let Some(t) = self.font_tex(&ctx, format!("sample:{}:{}", e.family, mono_default), &e.path, e.index, sample, 12.5) {
                    let sz = t.size_vec2() / ppp;
                    let w = ui.available_width();
                    let sz = if sz.x > w { sz * (w / sz.x) } else { sz };
                    let (sr, _) = ui.allocate_exact_size(Vec2::new(w, sz.y + 2.0), Sense::hover());
                    ui.painter().image(t.id(), Rect::from_min_size(Pos2::new(sr.left() + 2.0, sr.top() + 1.0), sz), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), theme.c("descriptionForeground"));
                }
            }
            return;
        }

        // ---- the open list
        egui::Frame::new()
            .fill(theme.c("editorWidget.background"))
            .stroke(Stroke::new(1.0, theme.c("widget.border")))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(6))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let te = ui.add(egui::TextEdit::singleline(&mut self.designer.font_query).desired_width(f32::INFINITY).hint_text(format!("{} Search fonts...", icons::SEARCH)));
                if self.designer.font_focus {
                    te.request_focus();
                    self.designer.font_focus = false;
                }
                ui.checkbox(&mut self.designer.font_mono_only, RichText::new("Monospace only").size(12.0));
                let Some(ix) = index else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Reading installed fonts...").size(12.0).color(theme.c("descriptionForeground")));
                    });
                    return;
                };
                let q = self.designer.font_query.to_lowercase();
                let list: Vec<crate::fonts::FontEntry> = ix.iter().filter(|e| (!self.designer.font_mono_only || e.mono) && (q.is_empty() || e.family.to_lowercase().contains(&q))).cloned().collect();
                ui.label(RichText::new(format!("{} fonts", list.len())).size(11.0).color(theme.c("descriptionForeground")));
                let row_h = 30.0;
                let mut chosen: Option<String> = None;
                egui::ScrollArea::vertical().id_salt(("fontlist", key)).max_height(300.0).auto_shrink([false, true]).show_rows(ui, row_h, list.len(), |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for e in &list[range] {
                        let (rr, rresp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
                        let selected = e.family.eq_ignore_ascii_case(&cur);
                        let h = ui.ctx().animate_bool(rresp.id, rresp.hovered());
                        if selected || h > 0.0 {
                            let c = if selected { theme.c("focusBorder").gamma_multiply(0.25) } else { theme.c("list.hoverBackground").gamma_multiply(h) };
                            ui.painter().rect_filled(rr.shrink2(Vec2::new(0.0, 1.0)), CornerRadius::same(4), c);
                        }
                        match self.font_tex(&ctx, format!("name:{}", e.family), &e.path, e.index, &e.family, 16.0) {
                            Some(t) => {
                                let sz = t.size_vec2() / ppp;
                                let maxw = rr.width() - 44.0;
                                let sz = if sz.x > maxw { sz * (maxw / sz.x) } else { sz };
                                ui.painter().image(t.id(), Rect::from_min_size(Pos2::new(rr.left() + 8.0, rr.center().y - sz.y / 2.0), sz), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), fg);
                            }
                            None => {
                                ui.painter().text(Pos2::new(rr.left() + 8.0, rr.center().y), Align2::LEFT_CENTER, &e.family, FontId::proportional(13.0), theme.c("descriptionForeground"));
                            }
                        }
                        if e.mono {
                            ui.painter().text(Pos2::new(rr.right() - 26.0, rr.center().y), Align2::CENTER_CENTER, "M", FontId::monospace(10.0), theme.c("descriptionForeground"));
                        }
                        if selected {
                            ui.painter().text(Pos2::new(rr.right() - 10.0, rr.center().y), Align2::CENTER_CENTER, icons::CHECK, icon_font(13.0), theme.c("focusBorder"));
                        }
                        if rresp.on_hover_text(e.path.display().to_string()).clicked() {
                            chosen = Some(e.family.clone());
                        }
                    }
                });
                if let Some(f) = chosen {
                    // keep a sane fallback behind the chosen font
                    let v = if mono_default { format!("{f}, Consolas") } else { f };
                    self.settings.set(key, json!(v));
                    self.designer.font_open = None;
                    if let Some(d) = self.active_doc_mut() {
                        d.galley_cache = None;
                    }
                }
            });
    }

    /// Slider bound to a numeric setting. `live` = write while dragging, otherwise on release.
    fn setting_slider(&mut self, ui: &mut egui::Ui, label: &str, key: &str, range: std::ops::RangeInclusive<f64>, step: f64, live: bool) -> egui::Response {
        let is_int = matches!(self.settings.def(key).map(|d| &d.kind), Some(crate::settings::Kind::Int { .. }));
        let tmp_id = Id::new(("designer-slider", key));
        let stored = if is_int { self.settings.int(key) as f64 } else { self.settings.float(key) };
        let mut v: f64 = ui.data(|d| d.get_temp(tmp_id)).unwrap_or(stored);
        let r = ui
            .horizontal(|ui| {
                ui.add_sized([86.0, 18.0], egui::Label::new(RichText::new(label).size(12.0).color(ui.visuals().text_color())).truncate());
                ui.spacing_mut().slider_width = (ui.available_width() - 56.0).max(40.0);
                ui.add(egui::Slider::new(&mut v, range).step_by(step).max_decimals(if is_int { 0 } else { 2 }))
            })
            .inner;
        let commit = |s: &mut crate::settings::Settings, v: f64| {
            if is_int {
                s.set(key, json!(v.round() as i64));
            } else {
                s.set(key, json!((v * 1000.0).round() / 1000.0));
            }
        };
        if r.dragged() && !live {
            ui.data_mut(|d| d.insert_temp(tmp_id, v));
        } else {
            ui.data_mut(|d| d.remove::<f64>(tmp_id));
            if (v - stored).abs() > 1e-9 {
                commit(&mut self.settings, v);
            }
        }
        r
    }

    // ================================================================ cheatsheet
    fn cheatsheet_body(&mut self, ui: &mut egui::Ui, theme: &Theme, in_window: bool) {
        let desc = theme.c("descriptionForeground");
        let fg = theme.c("foreground");
        ui.horizontal(|ui| {
            ui.label(RichText::new(icons::KEYBOARD).font(icon_font(18.0)).color(theme.c("activityBarBadge.background")));
            ui.label(RichText::new("Keyboard Shortcuts").size(16.0).color(fg));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if !in_window {
                    if icon_button(ui, theme, icons::CLOSE, "Close (Esc)", 14.0).clicked() {
                        self.cheatsheet.overlay = false;
                    }
                    if icon_button(ui, theme, icons::LINK_EXTERNAL, "Pop out into its own window (put it on a second monitor)", 14.0).clicked() {
                        self.cheatsheet.window = true;
                        self.cheatsheet.overlay = false;
                    }
                } else {
                    let pin = if self.cheatsheet.on_top { icons::PINNED } else { icons::PIN };
                    if icon_button(ui, theme, pin, "Always on top", 14.0).clicked() {
                        self.cheatsheet.on_top = !self.cheatsheet.on_top;
                        let level = if self.cheatsheet.on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                    }
                }
                if icon_button(ui, theme, icons::EDIT, "Change shortcuts (Controls)", 14.0).clicked() {
                    self.pending_cmds.push("workbench.action.openKeybindingsEditor".into());
                }
            });
        });
        ui.add_space(4.0);
        ui.add(egui::TextEdit::singleline(&mut self.cheatsheet.query).desired_width(f32::INFINITY).hint_text("Filter shortcuts..."));
        ui.add_space(6.0);
        let q = self.cheatsheet.query.to_lowercase();
        // most used first (counted every time a command runs), the rest grouped by category
        let mut used: Vec<(u32, String, String, &'static str, String)> = Vec::new();
        let mut groups: Vec<(String, Vec<(String, String, &'static str)>)> = Vec::new();
        for c in commands::COMMANDS {
            let Some(k) = self.kb.label(c.id) else { continue };
            let (g, t) = crate::controls::split_title(c);
            if !q.is_empty() && !format!("{g} {t} {k}").to_lowercase().contains(&q) {
                continue;
            }
            let n = self.usage.get(c.id).copied().unwrap_or(0);
            if n > 0 {
                used.push((n, t, k, c.id, g));
                continue;
            }
            match groups.iter_mut().find(|(n, _)| *n == g) {
                Some((_, v)) => v.push((t, k, c.id)),
                None => groups.push((g, vec![(t, k, c.id)])),
            }
        }
        used.sort_by(|a, b| b.0.cmp(&a.0));
        let ed: Vec<(&str, &str)> = EDITOR_KEYS.iter().copied().filter(|(k, t)| q.is_empty() || format!("{k} {t}").to_lowercase().contains(&q)).collect();
        let mut run: Option<&'static str> = None;
        egui::ScrollArea::vertical().id_salt(("cheats", in_window)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let kbg = theme.c("keybindingLabel.background");
            let kfg = theme.c("keybindingLabel.foreground");
            let row = |ui: &mut egui::Ui, title: &str, key: &str| -> egui::Response {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
                let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
                if hov > 0.0 {
                    ui.painter().rect_filled(r, CornerRadius::same(4), theme.c("list.hoverBackground").gamma_multiply(hov));
                }
                ui.painter().text(Pos2::new(r.left() + 6.0, r.center().y), Align2::LEFT_CENTER, title, FontId::proportional(12.5), fg);
                let g = ui.painter().layout_no_wrap(key.to_string(), FontId::monospace(11.5), kfg);
                let kr = Rect::from_min_size(Pos2::new(r.right() - g.size().x - 16.0, r.center().y - g.size().y / 2.0 - 2.0), g.size() + Vec2::new(10.0, 4.0));
                ui.painter().rect_filled(kr, CornerRadius::same(3), kbg);
                ui.painter().galley(kr.min + Vec2::new(5.0, 2.0), g, kfg);
                resp
            };
            if !used.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new("MOST USED").size(10.5).color(theme.c("focusBorder")).strong());
                for (n, t, k, id, g) in &used {
                    let r = row(ui, t, k);
                    ui.painter().text(Pos2::new(r.rect.right() - 130.0, r.rect.center().y), Align2::RIGHT_CENTER, format!("{g} · {n}x"), FontId::proportional(10.5), desc);
                    if r.on_hover_text("Click to run").clicked() {
                        run = Some(id);
                    }
                }
            }
            for (g, items) in &groups {
                ui.add_space(6.0);
                ui.label(RichText::new(g.to_uppercase()).size(10.5).color(desc).strong());
                for (t, k, id) in items {
                    if row(ui, t, k).on_hover_text("Click to run").clicked() {
                        run = Some(id);
                    }
                }
            }
            if !ed.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new("EDITOR").size(10.5).color(desc).strong());
                for (k, t) in ed {
                    row(ui, t, k);
                }
            }
        });
        if let Some(id) = run {
            if !in_window {
                self.cheatsheet.overlay = false;
            }
            self.pending_cmds.push(id.to_string());
        }
    }

    pub fn cheatsheet_ui(&mut self, ctx: &egui::Context, theme: &Theme) {
        if self.cheatsheet.overlay {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.cheatsheet.overlay = false;
            }
            let t = ctx.animate_bool_with_time(Id::new("cheat-open"), self.cheatsheet.overlay, self.anim);
            let screen = ctx.screen_rect();
            let h = (screen.height() - 140.0).clamp(240.0, 720.0);
            egui::Area::new(Id::new("cheatsheet"))
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 60.0 + (1.0 - ease_out(t)) * 16.0))
                .show(ctx, |ui| {
                    ui.multiply_opacity(ease_out(t).max(0.05));
                    egui::Frame::new()
                        .fill(theme.c("editorWidget.background"))
                        .stroke(Stroke::new(1.0, theme.c("widget.border")))
                        .corner_radius(CornerRadius::same(10))
                        .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(130) })
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_width(520.0);
                            ui.set_height(h);
                            self.cheatsheet_body(ui, theme, false);
                        });
                });
        }
        if self.cheatsheet.window {
            let vid = egui::ViewportId::from_hash_of("kav-cheatsheet");
            let level = if self.cheatsheet.on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
            let builder = egui::ViewportBuilder::default()
                .with_title("Kav IDE – Shortcuts")
                .with_inner_size([440.0, 720.0])
                .with_min_inner_size([300.0, 300.0])
                .with_window_level(level);
            let th = theme.clone();
            ctx.show_viewport_immediate(vid, builder, |ctx, _class| {
                egui::CentralPanel::default().frame(egui::Frame::new().fill(th.c("editor.background")).inner_margin(Margin::same(14))).show(ctx, |ui| {
                    self.cheatsheet_body(ui, &th, true);
                });
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.cheatsheet.window = false;
                }
            });
        }
    }
}

/// Paint the outside of a rounded card in `chrome` color (covers content that was painted
/// into the corners) and draw its border on top.
pub fn card_edges(painter: &egui::Painter, rect: Rect, radius: f32, chrome: Color32, border: Color32) {
    if radius > 0.5 {
        let mut mesh = egui::Mesh::default();
        let n = 8;
        let corners = [
            (rect.left_top(), Pos2::new(rect.left() + radius, rect.top() + radius), std::f32::consts::PI),
            (rect.right_top(), Pos2::new(rect.right() - radius, rect.top() + radius), 1.5 * std::f32::consts::PI),
            (rect.right_bottom(), Pos2::new(rect.right() - radius, rect.bottom() - radius), 0.0),
            (rect.left_bottom(), Pos2::new(rect.left() + radius, rect.bottom() - radius), 0.5 * std::f32::consts::PI),
        ];
        for (corner, center, a0) in corners {
            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(corner, chrome);
            for i in 0..=n {
                let a = a0 + (i as f32 / n as f32) * 0.5 * std::f32::consts::PI;
                mesh.colored_vertex(center + radius * Vec2::new(a.cos(), a.sin()), chrome);
            }
            for i in 0..n as u32 {
                mesh.add_triangle(base, base + 1 + i, base + 2 + i);
            }
        }
        painter.add(egui::Shape::mesh(mesh));
    }
    if border.a() > 0 {
        painter.rect_stroke(rect, CornerRadius::same(radius as u8), Stroke::new(1.0, border), egui::StrokeKind::Inside);
    }
}
