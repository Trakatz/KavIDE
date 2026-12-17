//! "Controls" screen - change shortcuts like in a game: click the key, press the new one.

use crate::app::*;
use crate::commands::{self, Combo};
use crate::theme::Theme;
use crate::ui::icon_font;
use crate::workbench::mix;
use crate::icons;
use egui::{Align2, Color32, CornerRadius, FontId, Id, Key, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2};

fn is_fkey(k: Key) -> bool {
    let n = k.name();
    n.len() > 1 && n.starts_with('F') && n[1..].chars().all(|c| c.is_ascii_digit())
}

/// Category and short name of a command ("View: Toggle Terminal" -> ("View", "Toggle Terminal")).
pub fn split_title(c: &commands::Command) -> (String, String) {
    match c.title.split_once(": ") {
        Some((g, t)) => (g.to_string(), t.to_string()),
        None if c.editor_only => ("Editor".to_string(), c.title.to_string()),
        None => ("General".to_string(), c.title.to_string()),
    }
}

impl App {
    pub fn open_controls(&mut self, ctx: &egui::Context) {
        self.controls.open = true;
        self.controls.listening = None;
        self.controls.note = None;
        self.cheatsheet.overlay = false;
        ctx.memory_mut(|m| {
            if let Some(f) = m.focused() {
                m.surrender_focus(f);
            }
        });
    }

    /// While waiting for a new key, swallow all keyboard input and use the first combo.
    pub fn controls_capture(&mut self, ctx: &egui::Context) {
        let Some(cmd) = self.controls.listening.clone() else { return };
        enum R {
            Set(String),
            Clear,
            Cancel,
            Refuse(String),
        }
        let mut r: Option<R> = None;
        ctx.input_mut(|i| {
            for ev in &i.events {
                if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = ev {
                    let ctrl = modifiers.ctrl || modifiers.command;
                    let plain = !ctrl && !modifiers.alt;
                    r = Some(match key {
                        Key::Escape if plain && !modifiers.shift => R::Cancel,
                        Key::Backspace | Key::Delete if plain && !modifiers.shift => R::Clear,
                        k if plain && !is_fkey(*k) => R::Refuse(format!("{} alone would block typing - add Alt or Ctrl", k.name())),
                        k => R::Set(commands::combo_text(&Combo { ctrl, shift: modifiers.shift, alt: modifiers.alt, key: *k })),
                    });
                    break;
                }
            }
            i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)));
        });
        let title = |id: &str| commands::find(id).map(|c| split_title(c).1).unwrap_or_else(|| id.to_string());
        match r {
            None => {}
            Some(R::Cancel) => self.controls.listening = None,
            Some(R::Refuse(msg)) => self.controls.note = Some((msg, true)),
            Some(R::Clear) => {
                let res = commands::set_user_binding(&cmd, None);
                self.kb.reload();
                self.controls.listening = None;
                self.controls.note = Some(match res {
                    Ok(_) => (format!("{} has no shortcut now", title(&cmd)), false),
                    Err(e) => (format!("Could not save keybindings.json: {e}"), true),
                });
            }
            Some(R::Set(key)) => {
                let taken: Vec<String> = self.kb.users_of(&key, &cmd).iter().map(|c| title(c)).collect();
                let res = commands::set_user_binding(&cmd, Some(&key));
                self.kb.reload();
                self.controls.listening = None;
                let label = commands::parse_combo(&key).map(|c| commands::combo_label(&c)).unwrap_or(key.clone());
                self.controls.note = Some(match res {
                    Err(e) => (format!("Could not save keybindings.json: {e}"), true),
                    Ok(_) if taken.is_empty() => (format!("{label}  ->  {}", title(&cmd)), false),
                    Ok(_) => (format!("{label}  ->  {}   (taken from: {})", title(&cmd), taken.join(", ")), true),
                });
            }
        }
    }

    pub fn controls_ui(&mut self, ctx: &egui::Context, theme: &Theme) {
        if !self.controls.open {
            return;
        }
        if self.controls.listening.is_none() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.controls.open = false;
            return;
        }
        let screen = ctx.screen_rect();
        let t = ctx.animate_bool_with_time(Id::new("controls-open"), true, self.anim);
        egui::Area::new(Id::new("controls-dim")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha((110.0 * t) as u8));
            if resp.clicked() && self.controls.listening.is_none() {
                self.controls.open = false;
            }
        });
        let w = (screen.width() - 80.0).clamp(420.0, 760.0);
        let h = (screen.height() - 120.0).clamp(320.0, 820.0);
        let accent = theme.c("focusBorder");
        let fg = theme.c("foreground");
        let desc = theme.c("descriptionForeground");
        let mut start: Option<String> = None;
        let mut reset: Option<String> = None;
        let mut reset_all = false;
        let mut close = false;
        let now = ctx.input(|i| i.time);
        egui::Area::new(Id::new("controls"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, (1.0 - crate::workbench::ease_out(t)) * 18.0))
            .show(ctx, |ui| {
                ui.multiply_opacity(crate::workbench::ease_out(t).max(0.05));
                egui::Frame::new()
                    .fill(theme.c("editorWidget.background"))
                    .stroke(Stroke::new(1.0, theme.c("widget.border")))
                    .corner_radius(CornerRadius::same(12))
                    .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 32, spread: 0, color: Color32::from_black_alpha(140) })
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(w);
                        ui.set_height(h);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(icons::KEYBOARD).font(icon_font(20.0)).color(accent));
                            ui.label(RichText::new("Controls").size(19.0).color(fg).strong());
                        });
                        ui.label(RichText::new("Click a key, then press the new shortcut.   Backspace = no shortcut   ·   Esc = cancel").size(12.0).color(desc));
                        ui.add(egui::TextEdit::singleline(&mut self.controls.query).desired_width(f32::INFINITY).hint_text("Search actions or keys..."));
                        if let Some((msg, warn)) = &self.controls.note {
                            let c = if *warn { theme.c("editorWarning.foreground") } else { theme.c("terminal.ansiGreen") };
                            ui.label(RichText::new(msg).size(12.5).color(c));
                        }
                        let q = self.controls.query.to_lowercase();
                        // group by category, keep the order of COMMANDS
                        let mut groups: Vec<(String, Vec<&'static commands::Command>)> = Vec::new();
                        for c in commands::COMMANDS {
                            let (g, title) = split_title(c);
                            let key = self.kb.label(c.id).unwrap_or_default();
                            if !q.is_empty() && !format!("{g} {title} {key}").to_lowercase().contains(&q) {
                                continue;
                            }
                            match groups.iter_mut().find(|(n, _)| *n == g) {
                                Some((_, v)) => v.push(c),
                                None => groups.push((g, vec![c])),
                            }
                        }
                        let list_h = h - 150.0;
                        let customized = commands::customized();
                        egui::ScrollArea::vertical().id_salt("controls-list").max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for (g, cmds) in &groups {
                                ui.add_space(8.0);
                                ui.label(RichText::new(g.to_uppercase()).size(11.0).color(desc).strong());
                                for c in cmds {
                                    let (_, title) = split_title(c);
                                    let (row, rresp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
                                    let hov = ui.ctx().animate_bool(rresp.id, rresp.hovered());
                                    if hov > 0.0 {
                                        ui.painter().rect_filled(row, CornerRadius::same(6), theme.c("list.hoverBackground").gamma_multiply(hov * 0.7));
                                    }
                                    ui.painter().text(Pos2::new(row.left() + 10.0, row.center().y), Align2::LEFT_CENTER, &title, FontId::proportional(13.5), fg);
                                    // key button
                                    let kb_rect = Rect::from_min_size(Pos2::new(row.right() - 230.0, row.top() + 3.0), Vec2::new(180.0, row.height() - 6.0));
                                    let kresp = ui.interact(kb_rect, Id::new(("ctl-key", c.id)), Sense::click());
                                    let listening = self.controls.listening.as_deref() == Some(c.id);
                                    let label = self.kb.label(c.id);
                                    let khov = ui.ctx().animate_bool(kresp.id, kresp.hovered());
                                    let base = theme.c("input.background");
                                    ui.painter().rect_filled(kb_rect, CornerRadius::same(6), mix(base, theme.c("list.hoverBackground"), khov));
                                    let stroke = if listening {
                                        let pulse = ((now * 5.0).sin() * 0.5 + 0.5) as f32;
                                        Stroke::new(1.5, mix(accent.gamma_multiply(0.5), accent, pulse))
                                    } else {
                                        Stroke::new(1.0, mix(theme.c("widget.border"), accent, khov * 0.6))
                                    };
                                    ui.painter().rect_stroke(kb_rect, CornerRadius::same(6), stroke, egui::StrokeKind::Inside);
                                    let (text, col) = if listening {
                                        (">  press keys  <".to_string(), accent)
                                    } else {
                                        match &label {
                                            Some(l) => (l.clone(), fg),
                                            None => ("-".to_string(), desc),
                                        }
                                    };
                                    ui.painter().text(kb_rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.5), col);
                                    if kresp.on_hover_text("Click, then press the new shortcut").clicked() {
                                        start = Some(c.id.to_string());
                                    }
                                    // reset to default
                                    let custom = customized.contains(c.id);
                                    let rr = Rect::from_center_size(Pos2::new(row.right() - 30.0, row.center().y), Vec2::splat(24.0));
                                    if custom {
                                        let rresp2 = ui.interact(rr, Id::new(("ctl-reset", c.id)), Sense::click());
                                        let rh = ui.ctx().animate_bool(rresp2.id, rresp2.hovered());
                                        if rh > 0.0 {
                                            ui.painter().rect_filled(rr, CornerRadius::same(5), theme.c("toolbar.hoverBackground").gamma_multiply(rh));
                                        }
                                        ui.painter().text(rr.center(), Align2::CENTER_CENTER, icons::DISCARD, icon_font(14.0), mix(desc, fg, rh));
                                        let def = commands::default_keys(c.id).first().and_then(|k| commands::parse_combo(k)).map(|k| commands::combo_label(&k)).unwrap_or_else(|| "none".into());
                                        if rresp2.on_hover_text(format!("Reset to default ({def})")).clicked() {
                                            reset = Some(c.id.to_string());
                                        }
                                    }
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if crate::ui::secondary_button(ui, theme, "Reset all keys", 140.0).clicked() {
                                reset_all = true;
                            }
                            if ui.link(RichText::new("Open keybindings.json").size(12.0).color(theme.c("textLink.foreground"))).clicked() {
                                self.pending_cmds.push("workbench.action.openGlobalKeybindings".into());
                                close = true;
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if crate::ui::primary_button(ui, theme, "Done", 110.0).clicked() {
                                    close = true;
                                }
                            });
                        });
                    });
            });
        if self.controls.listening.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if let Some(id) = start {
            self.controls.listening = Some(id);
            self.controls.note = None;
        }
        if let Some(id) = reset {
            let _ = commands::reset_user_binding(&id);
            self.kb.reload();
            self.controls.note = Some(("Back to default".into(), false));
        }
        if reset_all {
            let _ = commands::reset_all_bindings();
            self.kb.reload();
            self.controls.note = Some(("All shortcuts are back to default".into(), false));
        }
        if close {
            self.controls.open = false;
            self.controls.listening = None;
        }
    }
}
