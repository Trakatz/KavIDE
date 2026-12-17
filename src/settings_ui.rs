//! VS Code-like settings editor.

use crate::icons;
use crate::settings::{Kind, Settings, CATEGORIES};
use crate::theme::Theme;
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use serde_json::Value;

#[derive(Default)]
pub struct State {
    pub query: String,
    pub category: usize,
    pub focus_search: bool,
    pub edit_buffers: std::collections::HashMap<String, String>,
    pub scroll_to_top: bool,
}

pub enum Action {
    OpenJson,
    OpenKeybindings,
    OpenThemesFolder,
    Changed(String),
}

pub fn show(ui: &mut egui::Ui, st: &mut State, s: &mut Settings, theme: &Theme, theme_names: &[String]) -> Vec<Action> {
    let mut actions = Vec::new();
    let bg = theme.c("editor.background");
    let rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(rect, 0.0, bg);
    let fg = theme.c("foreground");
    let desc = theme.c("descriptionForeground");
    let content_w = (rect.width() - 40.0).min(1100.0);
    let left = rect.left() + ((rect.width() - content_w) / 2.0).max(20.0);
    let inner = Rect::from_min_max(Pos2::new(left, rect.top() + 14.0), Pos2::new(left + content_w, rect.bottom()));
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    let ui = &mut ui;

    // search box + json button
    ui.horizontal(|ui| {
        let te = egui::TextEdit::singleline(&mut st.query)
            .hint_text(format!("{}  Search settings", icons::SEARCH))
            .desired_width(content_w - 44.0)
            .margin(egui::Margin::symmetric(8, 6))
            .font(FontId::proportional(14.0));
        let r = ui.add(te);
        if st.focus_search {
            r.request_focus();
            st.focus_search = false;
        }
        let b = ui.add(egui::Button::new(RichText::new(icons::JSON).size(16.0)).frame(false)).on_hover_text("Open Settings (JSON)");
        if b.clicked() {
            actions.push(Action::OpenJson);
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("User").color(fg).strong());
        ui.label(RichText::new(format!("  {}", crate::paths::settings_file().display())).color(desc).size(11.0));
    });
    let sep_y = ui.cursor().top() + 4.0;
    ui.painter().line_segment([Pos2::new(inner.left(), sep_y), Pos2::new(inner.right(), sep_y)], Stroke::new(1.0, theme.c("panel.border")));
    ui.add_space(10.0);
    if let Some(e) = &s.error {
        ui.label(RichText::new(format!("{} {e}", icons::ERROR)).color(theme.c("errorForeground")));
    }

    let q = st.query.trim().to_lowercase();
    let body = ui.available_rect_before_wrap();
    let toc_w = if content_w > 700.0 { 180.0 } else { 0.0 };
    // table of contents
    if toc_w > 0.0 {
        let toc = Rect::from_min_max(body.min, Pos2::new(body.left() + toc_w, body.bottom()));
        let mut tui = ui.new_child(egui::UiBuilder::new().max_rect(toc).layout(egui::Layout::top_down(egui::Align::Min)));
        for (i, c) in CATEGORIES.iter().enumerate() {
            let count = s.defs.iter().filter(|d| (i == 0 && d.common) || d.category == *c).filter(|d| q.is_empty() || matches(d, &q)).count();
            if !q.is_empty() && count == 0 {
                continue;
            }
            let (r, resp) = tui.allocate_exact_size(Vec2::new(toc_w - 10.0, 24.0), Sense::click());
            let sel = st.category == i && q.is_empty();
            if sel {
                tui.painter().rect_filled(r, 3.0, theme.c("list.inactiveSelectionBackground"));
            } else if resp.hovered() {
                tui.painter().rect_filled(r, 3.0, theme.c("list.hoverBackground"));
            }
            let label = if q.is_empty() { c.to_string() } else { format!("{c} ({count})") };
            tui.painter().text(Pos2::new(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(13.0), if sel { fg } else { desc.lerp_to_gamma(fg, 0.5) });
            if resp.clicked() {
                st.category = i;
                st.query.clear();
                st.scroll_to_top = true;
            }
        }
    }
    let list = Rect::from_min_max(Pos2::new(body.left() + toc_w + 10.0, body.top()), body.max);
    let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(list).layout(egui::Layout::top_down(egui::Align::Min)));
    let mut sa = egui::ScrollArea::vertical().id_salt("settings-list").auto_shrink([false, false]);
    if st.scroll_to_top {
        sa = sa.vertical_scroll_offset(0.0);
        st.scroll_to_top = false;
    }
    let defs = s.defs.clone();
    sa.show(&mut lui, |ui| {
        ui.set_width(list.width() - 16.0);
        let mut last_cat = "";
        for def in defs.iter() {
            let show = if q.is_empty() {
                (st.category == 0 && def.common) || CATEGORIES.get(st.category) == Some(&def.category)
            } else {
                matches(def, &q)
            };
            if !show {
                continue;
            }
            if def.category != last_cat && (!q.is_empty() || st.category != 0) {
                last_cat = def.category;
                ui.add_space(8.0);
                ui.label(RichText::new(def.category).size(20.0).color(theme.c("settings.headerForeground")).family(crate::fonts::bold()));
                ui.add_space(6.0);
            } else if st.category == 0 && q.is_empty() && last_cat.is_empty() {
                last_cat = "x";
                ui.label(RichText::new("Commonly Used").size(20.0).color(theme.c("settings.headerForeground")).family(crate::fonts::bold()));
                ui.add_space(6.0);
            }
            let top = ui.cursor().top();
            let modified = s.is_modified(def.key);
            let item_resp = ui.scope(|ui| {
                ui.add_space(6.0);
                let (prefix, name) = def.title();
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    if !prefix.is_empty() {
                        ui.label(RichText::new(format!("{prefix}: ")).color(fg).size(13.5));
                    }
                    ui.label(RichText::new(name).color(fg).size(13.5).family(crate::fonts::bold()));
                    if modified {
                        ui.label(RichText::new("  Modified").color(desc).size(11.0).italics());
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.add(egui::Label::new(RichText::new(def.description).color(desc).size(12.5)).wrap());
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    let changed = control(ui, st, s, def, theme, theme_names, &mut actions);
                    if changed {
                        actions.push(Action::Changed(def.key.to_string()));
                    }
                });
                ui.add_space(10.0);
            });
            let r = Rect::from_min_max(Pos2::new(list.left(), top), Pos2::new(list.right() - 16.0, item_resp.response.rect.bottom()));
            let hovered = ui.rect_contains_pointer(r);
            if hovered {
                ui.painter().rect_filled(r, 0.0, theme.c("list.hoverBackground").gamma_multiply(0.35));
            }
            if modified {
                ui.painter().line_segment([Pos2::new(r.left() + 3.0, r.top() + 6.0), Pos2::new(r.left() + 3.0, r.bottom() - 8.0)], Stroke::new(2.0, theme.c("settings.modifiedItemIndicator")));
            }
            // gear menu
            if hovered || modified {
                let gear = Rect::from_center_size(Pos2::new(r.right() - 16.0, r.top() + 16.0), Vec2::splat(20.0));
                let gr = ui.interact(gear, egui::Id::new(("gear", def.key)), Sense::click());
                ui.painter().text(gear.center(), Align2::CENTER_CENTER, icons::GEAR, FontId::proportional(14.0), if gr.hovered() { fg } else { desc });
                let popup_id = egui::Id::new(("gear-popup", def.key));
                if gr.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(popup_id));
                }
                egui::popup::popup_below_widget(ui, popup_id, &gr, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                    ui.set_min_width(180.0);
                    if ui.button("Reset Setting").clicked() {
                        s.reset(def.key);
                        st.edit_buffers.remove(def.key);
                        actions.push(Action::Changed(def.key.to_string()));
                    }
                    if ui.button("Copy Setting ID").clicked() {
                        ui.ctx().copy_text(def.key.to_string());
                    }
                    if ui.button("Copy Setting as JSON").clicked() {
                        ui.ctx().copy_text(format!("\"{}\": {}", def.key, s.raw(def.key)));
                    }
                });
            }
        }
        ui.add_space(40.0);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            if ui.link("Edit keyboard shortcuts (keybindings.json)").clicked() {
                actions.push(Action::OpenKeybindings);
            }
            ui.label("  ·  ");
            if ui.link("Open themes folder").clicked() {
                actions.push(Action::OpenThemesFolder);
            }
        });
        ui.add_space(40.0);
    });
    actions
}

fn matches(d: &crate::settings::Def, q: &str) -> bool {
    let (p, n) = d.title();
    d.key.to_lowercase().contains(q) || d.description.to_lowercase().contains(q) || format!("{p} {n}").to_lowercase().contains(q)
}

fn control(ui: &mut egui::Ui, st: &mut State, s: &mut Settings, def: &crate::settings::Def, theme: &Theme, theme_names: &[String], actions: &mut Vec<Action>) -> bool {
    let key = def.key;
    let w = 320.0;
    match &def.kind {
        Kind::Bool => {
            let mut v = s.bool(key);
            if ui.checkbox(&mut v, "").changed() {
                s.set(key, Value::Bool(v));
                return true;
            }
        }
        Kind::Int { min, max } => {
            let mut v = s.int(key);
            let r = ui.add(egui::DragValue::new(&mut v).range(*min..=*max).speed(0.2));
            if r.changed() {
                s.set(key, Value::from(v));
                return true;
            }
        }
        Kind::Float { min, max } => {
            let mut v = s.float(key);
            let r = ui.add(egui::DragValue::new(&mut v).range(*min..=*max).speed(0.01).fixed_decimals(2));
            if r.changed() {
                s.set(key, serde_json::json!((v * 100.0).round() / 100.0));
                return true;
            }
        }
        Kind::Str => {
            let buf = st.edit_buffers.entry(key.to_string()).or_insert_with(|| s.str(key));
            let r = ui.add(egui::TextEdit::singleline(buf).desired_width(w * 1.4).margin(egui::Margin::symmetric(6, 3)));
            if r.lost_focus() || (r.changed() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                let v = buf.clone();
                if v != s.str(key) {
                    s.set(key, Value::String(v));
                    return true;
                }
            }
            if !r.has_focus() && *buf != s.str(key) {
                *buf = s.str(key);
            }
        }
        Kind::Enum(opts) => {
            let cur = s.str(key);
            let mut changed = false;
            egui::ComboBox::from_id_salt(key).width(w).selected_text(cur.replace('\n', "\\n").replace('\r', "\\r")).show_ui(ui, |ui| {
                for o in opts.iter() {
                    if ui.selectable_label(cur == *o, o.replace('\n', "\\n").replace('\r', "\\r")).clicked() {
                        s.set(key, Value::String(o.to_string()));
                        changed = true;
                    }
                }
            });
            return changed;
        }
        Kind::Theme => {
            let cur = s.str(key);
            let mut changed = false;
            egui::ComboBox::from_id_salt(key).width(w).selected_text(&cur).show_ui(ui, |ui| {
                for o in theme_names {
                    if ui.selectable_label(&cur == o, o).clicked() {
                        s.set(key, Value::String(o.clone()));
                        changed = true;
                    }
                }
            });
            return changed;
        }
        Kind::Object => {
            let v = s.raw(key);
            let preview = serde_json::to_string(&v).unwrap_or_default();
            let short: String = preview.chars().take(80).collect();
            ui.label(RichText::new(if preview.len() > 80 { format!("{short}…") } else { short }).monospace().color(theme.c("descriptionForeground")));
            if ui.link("Edit in settings.json").clicked() {
                // make sure the key exists so the user sees it
                if !s.is_modified(key) {
                    s.set_force(key, v);
                }
                actions.push(Action::OpenJson);
            }
        }
    }
    let _ = Color32::WHITE;
    false
}
