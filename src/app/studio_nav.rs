//! Painel lateral estilo SetLab StudioSidePanel — faixas arrastáveis sem abrir Library full.

use super::*;
use eframe::egui::{self, pos2, vec2, Align2, FontId, Rect, Sense, Stroke};

const SIDE_ROW_H: f32 = 36.0;

fn demo_capture_mode() -> bool {
    std::env::var("MIXSTUDIO_DEMO_TAB").is_ok() || std::env::var("MIXSTUDIO_SCREENSHOT").is_ok()
}

fn demo_row_artist(title: &str, artist: &str) -> String {
    if !artist.is_empty() {
        return artist.to_string();
    }
    let t = title.to_lowercase();
    if t.contains("kick") {
        "Kick Lab".into()
    } else if t.contains("pad") {
        "Pad Unit".into()
    } else if t.contains("bass") {
        "Low End".into()
    } else if t.contains("rave") {
        "Raver".into()
    } else {
        String::new()
    }
}

impl App {
    /// Rows shown in the transition sidebar track picker (display only; does not alter the library index).
    pub(super) fn studio_track_picker_rows(&self) -> Vec<(String, String, String, Option<f64>, Option<String>)> {
        let demo_dedupe = demo_capture_mode() || self.demo_shell_pinned;
        let mut seen_paths = std::collections::HashSet::new();
        let mut seen_titles = std::collections::HashSet::new();
        self.lib_view
            .iter()
            .filter_map(|&idx| {
                self.library_entries().get(idx).map(|e| {
                    let title = if e.title.is_empty() {
                        e.filename().to_string()
                    } else {
                        e.title.clone()
                    };
                    (
                        e.path.clone(),
                        title,
                        e.artist.clone(),
                        e.bpm,
                        e.key.clone(),
                    )
                })
            })
            .filter(|(path, title, ..)| {
                if !demo_dedupe {
                    return true;
                }
                if !seen_paths.insert(path.clone()) {
                    return false;
                }
                let tkey = title.trim().to_lowercase();
                seen_titles.insert(tkey)
            })
            .collect()
    }
    pub(super) fn studio_sidebar_body(&mut self, ui: &mut egui::Ui) {
        if self.shell_view() == super::shell::ShellView::Library {
            self.studio_sidebar_library_mode(ui);
            return;
        }
        self.studio_sidebar_arrange(ui);
    }

    fn studio_sidebar_library_mode(&mut self, ui: &mut egui::Ui) {
        if ui.add(egui::Button::new(egui::RichText::new("← Arrangement").size(12.0))).clicked() {
            self.top = 3;
            self.tab = Tab::Playlist;
        }
        ui.add_space(8.0);
        sidebar_caption(ui, "Full library");
        ui.label(egui::RichText::new(format!("{} indexed tracks", self.lib.index.entries.len())).size(11.0).color(DIM));
        ui.add_space(6.0);
        if ui.button("Add music folder…").clicked() {
            self.pick_folder();
        }
        ui.label(egui::RichText::new("Imports, filters and table stay here.").size(11.0).color(MUTED));
    }

    fn studio_sidebar_arrange(&mut self, ui: &mut egui::Ui) {
        if self.tab == Tab::Playlist {
            self.library_ui.side_tab = 1;
        }
        let tab = self.library_ui.side_tab;
        egui::Frame::none()
            .fill(CTRL_FILL)
            .rounding(6.0)
            .inner_margin(2.0)
            .stroke(Stroke::new(1.0_f32, LINE_SOFT))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if theme::seg_button(ui, "Library", tab == 0).clicked() {
                        self.library_ui.side_tab = 0;
                    }
                    if theme::seg_button(ui, "Playlist", tab == 1).clicked() {
                        self.library_ui.side_tab = 1;
                    }
                });
            });
        ui.add_space(6.0);
        if self.tab == Tab::Transition || tab == 0 {
            self.studio_track_picker(ui);
        } else {
            self.studio_mix_nav(ui);
        }
    }

    fn studio_track_picker(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("⌕").color(MUTED));
            let clear = !self.lib_q.is_empty();
            ui.add(
                egui::TextEdit::singleline(&mut self.lib_q)
                    .hint_text("Search title, artist, key…")
                    .desired_width(ui.available_width() - if clear { 22.0 } else { 0.0 }),
            );
            if clear
                && ui
                    .add(egui::Button::new("×").frame(false).small())
                    .on_hover_text("Clear")
                    .clicked()
            {
                self.lib_q.clear();
            }
        });
        let ref_key = self.lib_ref().map(|(_, k, _)| k.clone()).unwrap_or_else(|| "8B".into());
        ui.horizontal(|ui| {
            toggle_button(ui, &mut self.lib_key, &format!("Compatible with {ref_key}"));
        });
        ui.horizontal(|ui| {
            toggle_button(ui, &mut self.lib_bpm, "BPM ±6%");
            if self.lib_bpm && self.lib_pct < 5.9 {
                self.lib_pct = 6.0;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("+ Folder").clicked() {
                    self.pick_folder();
                }
            });
        });
        self.refresh_library_view();
        ui.add_space(4.0);
        let avail = ui.available_height() - 52.0;
        let mut listen = None;
        let mut insert = None;
        egui::ScrollArea::vertical()
            .id_salt("studio_nav_tracks")
            .max_height(avail.max(120.0))
            .show(ui, |ui| {
                if self.lib_view.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new(if self.lib.cfg.folders.is_empty() {
                            "Add a music folder, then drag tracks onto the timeline."
                        } else {
                            "No matches — clear search or turn off Harmonic / BPM filters."
                        })
                        .size(11.5)
                        .color(DIM),
                    );
                    return;
                }
                let rows = self.studio_track_picker_rows();
                let demo_fill = demo_capture_mode() || self.demo_shell_pinned;
                for (path, title, artist, bpm, key) in rows {
                    let artist = if demo_fill {
                        demo_row_artist(&title, &artist)
                    } else {
                        artist
                    };
                    if self.studio_nav_row(ui, &path, &title, &artist, bpm, key.as_deref(), &mut listen, &mut insert) {
                        break;
                    }
                }
            });
        if let Some((path, title)) = listen {
            self.toggle_listen(path, title, ui.ctx());
        }
        if let Some(path) = insert {
            self.lib_add(vec![path]);
        }
        self.studio_nav_footer(ui);
    }

    fn studio_nav_row(
        &mut self,
        ui: &mut egui::Ui,
        path: &str,
        title: &str,
        artist: &str,
        bpm: Option<f64>,
        key: Option<&str>,
        listen: &mut Option<(String, String)>,
        insert: &mut Option<String>,
    ) -> bool {
        let in_mix = self.mix.tracks.iter().any(|t| t.path == path);
        let preview = self.listening(path);
        let selected = self.lib_sel.contains(path);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), SIDE_ROW_H), Sense::click_and_drag());
        let p = ui.painter();
        if selected || response.hovered() {
            p.rect_filled(rect, 6.0, if selected { FOCUS_SOFT } else { CTRL_HOVER });
        }
        let key_lbl = key.unwrap_or("—");
        chip_at(p, pos2(rect.left() + 4.0, rect.top() + 10.0), key_lbl, key_col(key_lbl));
        let text_left = rect.left() + 52.0;
        p.text(
            pos2(text_left, rect.top() + 5.0),
            Align2::LEFT_TOP,
            title,
            FontId::proportional(12.0),
            if in_mix { MUTED } else { TXT },
        );
        if !artist.is_empty() {
            p.text(
                pos2(text_left, rect.top() + 20.0),
                Align2::LEFT_TOP,
                artist,
                FontId::proportional(10.5),
                DIM,
            );
        }
        let dur = self
            .library_entries()
            .iter()
            .find(|e| e.path == path)
            .map(|e| fmt_t(e.duration))
            .unwrap_or_else(|| "—".into());
        let right = if in_mix {
            "In mix".to_string()
        } else {
            format!("{:.0}", bpm.unwrap_or(0.0))
        };
        let sub = if in_mix {
            bpm.map(|b| format!("{b:.0}")).unwrap_or_else(|| "—".into())
        } else {
            dur
        };
        p.text(
            pos2(rect.right() - 8.0, rect.top() + 9.0),
            Align2::RIGHT_TOP,
            &right,
            FontId::proportional(11.0),
            if in_mix { FOCUS } else { TXT },
        );
        p.text(
            pos2(rect.right() - 8.0, rect.top() + 22.0),
            Align2::RIGHT_TOP,
            &sub,
            FontId::proportional(9.5),
            MUTED,
        );
        if response.hovered() || preview {
            let play_r = Rect::from_center_size(pos2(rect.right() - 28.0, rect.center().y), vec2(22.0, 22.0));
            let add_r = Rect::from_center_size(pos2(rect.right() - 52.0, rect.center().y), vec2(22.0, 22.0));
            if ui.interact(add_r, ui.id().with(("add", path)), Sense::click()).clicked() {
                *insert = Some(path.to_string());
                return true;
            }
            if ui
                .interact(play_r, ui.id().with(("prev", path)), Sense::click())
                .on_hover_text(if preview { "Stop preview" } else { "Preview" })
                .clicked()
            {
                if preview {
                    self.stop_listen();
                } else {
                    *listen = Some((path.to_string(), title.to_string()));
                }
            }
            p.circle_stroke(add_r.center(), 10.0, Stroke::new(1.0_f32, LINE));
            p.text(add_r.center(), Align2::CENTER_CENTER, "+", FontId::proportional(14.0), TXT);
        }
        if response.drag_started() && !self.arrangement_locked() {
            response.dnd_set_drag_payload(LibDrag(vec![path.to_string()]));
        }
        if response.clicked() {
            if ui.input(|i| i.modifiers.command) {
                if selected {
                    self.lib_sel.remove(path);
                } else {
                    self.lib_sel.insert(path.to_string());
                }
            } else {
                self.lib_sel.clear();
                self.lib_sel.insert(path.to_string());
            }
        }
        if response.double_clicked() && !self.arrangement_locked() {
            *insert = Some(path.to_string());
            return true;
        }
        false
    }

    fn studio_mix_nav(&mut self, ui: &mut egui::Ui) {
        let order = self.mix.main_order();
        ui.horizontal(|ui| {
            let ref_key = self
                .lib_ref()
                .map(|(_, k, _)| k.clone())
                .unwrap_or_else(|| self.mix.tracks.first().map(|t| t.key.clone()).unwrap_or_else(|| "8B".into()));
            toggle_button(ui, &mut self.lib_key, &format!("Compatible with {ref_key}"));
            toggle_button(ui, &mut self.lib_bpm, "BPM ±6%");
            if self.lib_bpm && self.lib_pct < 5.9 {
                self.lib_pct = 6.0;
            }
        });
        ui.add_space(4.0);
        if order.is_empty() {
            ui.label(egui::RichText::new("Empty mix — drag tracks from Library tab.").size(11.5).color(DIM));
            self.studio_playlist_footer(ui, 0);
            return;
        }
        let row_data: Vec<(usize, String, String, f64, usize, f64, f64)> = order
            .iter()
            .map(|&ti| {
                let t = &self.mix.tracks[ti];
                (
                    ti,
                    t.key.clone(),
                    t.title.clone(),
                    t.bpm,
                    t.lane,
                    t.start_beat,
                    self.sec(t.start_beat),
                )
            })
            .collect();
        let trans_data: Vec<Option<(String, C, String)>> = order
            .windows(2)
            .map(|w| {
                let o = w[0];
                let i = w[1];
                let (_, col, lab) = crate::automix::rate(&self.ao_item(o), &self.ao_item(i));
                let pct = (self.mix.tracks[i].bpm / self.mix.tracks[o].bpm - 1.0) * 100.0;
                let preset = self.mix.tracks[i].trans.preset.name().to_string();
                Some((preset, compat_col(col), format!("{lab} {:+.1}%", pct)))
            })
            .collect();
        egui::ScrollArea::vertical().id_salt("studio_mix_rows").show(ui, |ui| {
            for (k, (ti, key, title, bpm, lane, start, at)) in row_data.iter().enumerate() {
                let sel = self.sel == Some(*ti);
                let playing = self.playing() && self.sel == Some(*ti);
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), SIDE_ROW_H), Sense::click());
                if response.clicked() {
                    self.sel = Some(*ti);
                    self.sel_in = None;
                    self.tab = Tab::Track;
                }
                {
                let p = ui.painter_at(rect);
                if sel || response.hovered() {
                    p.rect_filled(rect, 6.0, if sel { FOCUS_SOFT } else if playing { CTRL_HOVER } else { CTRL_HOVER });
                }
                p.text(
                    pos2(rect.left() + 6.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    format!("{}", k + 1),
                    FontId::proportional(11.0),
                    MUTED,
                );
                chip_at(&p, pos2(rect.left() + 22.0, rect.center().y), key.as_str(), key_col(key));
                p.text(pos2(rect.left() + 58.0, rect.top() + 4.0), Align2::LEFT_TOP, title, FontId::proportional(12.0), TXT);
                let bar = start / 4.0 + 1.0;
                p.text(
                    pos2(rect.left() + 58.0, rect.bottom() - 4.0),
                    Align2::LEFT_BOTTOM,
                    format!("Deck {} · bar {:.0} · {}", lane + 1, bar, fmt_t(*at)),
                    FontId::proportional(10.0),
                    DIM,
                );
                p.text(
                    pos2(rect.right() - 6.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{:.0} BPM", bpm),
                    FontId::proportional(11.0),
                    TXT,
                );
                }
                if let Some(Some((preset, col, meta))) = trans_data.get(k) {
                    let (tr, tr_resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
                    let dot = tr.left() + 10.0;
                    let p2 = ui.painter_at(tr);
                    p2.circle_filled(pos2(dot, tr.center().y), 3.0, *col);
                    p2.text(
                        pos2(dot + 10.0, tr.center().y),
                        Align2::LEFT_CENTER,
                        format!("{preset} · {meta}"),
                        FontId::proportional(10.0),
                        MUTED,
                    );
                    if tr_resp.clicked() {
                        if let Some((_, incoming, _, _)) = self.mix.logical_transitions().get(k) {
                            self.sel = None;
                            self.sel_in = Some(*incoming);
                            self.tab = Tab::Transition;
                        }
                    }
                    tr_resp.on_hover_text("Open transition editor");
                }
            }
        });
        self.studio_playlist_footer(ui, order.len());
    }

    fn studio_playlist_footer(&mut self, ui: &mut egui::Ui, n: usize) {
        ui.add_space(6.0);
        egui::Frame::none()
            .fill(ROW)
            .rounding(6.0)
            .inner_margin(8.0)
            .stroke(Stroke::new(1.0_f32, LINE_SOFT))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!("{n} tracks in mix"))
                        .size(11.0)
                        .color(DIM),
                );
            });
    }

    fn studio_nav_footer(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        egui::Frame::none()
            .fill(ROW)
            .rounding(6.0)
            .inner_margin(8.0)
            .stroke(Stroke::new(1.0_f32, LINE_SOFT))
            .show(ui, |ui| {
                let n = self.lib_view.len();
                let total = self.library_entries().len();
                ui.label(
                    egui::RichText::new(format!("{n} tracks · {total} indexed"))
                        .size(11.0)
                        .color(DIM),
                );
                if self.lib.scanning {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Scanning…");
                    });
                } else if self.lib.analysing.1 > 0 {
                    let (d, t) = self.lib.analysing;
                    ui.label(egui::RichText::new(format!("Analysing {d}/{t}")).size(11.0).color(DIM));
                }
            });
    }
}

fn sidebar_caption(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text.to_uppercase()).size(10.5).color(MUTED).strong());
}

fn chip_at(p: &egui::Painter, center: egui::Pos2, text: &str, col: C) {
    let galley = p.layout_no_wrap(text.to_string(), FontId::proportional(11.0), col);
    let size = galley.size() + vec2(10.0, 4.0);
    let rect = Rect::from_center_size(center, size);
    p.rect_filled(rect, 4.0, col.gamma_multiply(0.32));
    p.galley(rect.min + vec2(5.0, 2.0), galley, col);
}