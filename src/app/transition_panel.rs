//! Three-level transition inspector (boards 01–04).

use super::*;
use super::color_oklch::oklch;
use eframe::egui::{self, vec2};
use std::sync::atomic::{AtomicU64, Ordering};

static TRANSITION_PANEL_DRAWS: AtomicU64 = AtomicU64::new(0);
static TRANSITION_PANEL_MEASURED_H: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0);

pub(super) fn transition_panel_draw_count() -> u64 {
    TRANSITION_PANEL_DRAWS.load(Ordering::Relaxed)
}

const H_L1: f32 = 164.0;
const H_L2: f32 = 184.0;
const H_L3: f32 = 236.0;
fn preset_seg_on() -> C {
    oklch(0.32, 0.02, 255.0)
}

impl App {
    pub(super) fn transition_inspector_height(&self) -> f32 {
        if self.tab != Tab::Transition {
            return 272.0;
        }
        if self.trans_l3_open {
            H_L3
        } else if self.trans_stems_open {
            H_L2
        } else {
            H_L1
        }
    }

    pub(super) fn sync_transition_ui_from_timeline(&mut self) {
        if self.tab != Tab::Transition {
            return;
        }
        let Some(i) = self.sel_in else { return };
        let transitions = self.mix.logical_transitions();
        let Some((o, _, _, _)) = transitions.iter().find(|x| x.1 == i) else {
            return;
        };
        let o = *o;
        let stem_editing = self.auto_track == Some(o)
            || self.auto_track == Some(i)
            || self.mix.tracks[o].stem_view > 0
            || self.mix.tracks[i].stem_view > 0;
        if stem_editing {
            self.trans_stems_open = true;
        }
    }

    fn beat_ratio_label(&self, incoming: usize, ratio: u8) -> String {
        if ratio != 0 {
            return crate::model::RATIOS[ratio as usize].0.to_string();
        }
        let mult = self.mix.tracks[incoming].beat_mult;
        let tag = if (mult - 1.0).abs() < 0.02 {
            "1:1"
        } else if (mult - 0.5).abs() < 0.02 {
            "2:1"
        } else if (mult - 2.0).abs() < 0.02 {
            "1:2"
        } else if (mult - 1.5).abs() < 0.02 {
            "2:3"
        } else if (mult - 2.0 / 3.0).abs() < 0.02 {
            "3:2"
        } else {
            "1:1"
        };
        format!("Auto ({tag})")
    }

    fn paint_chevron(&self, ui: &mut egui::Ui, down: bool) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
        let p = ui.painter_at(rect);
        let c = rect.center();
        let dy = if down { 1.0 } else { -1.0 };
        p.add(egui::Shape::convex_polygon(
            vec![
                pos2(c.x - 5.0, c.y - 2.0 * dy),
                pos2(c.x + 5.0, c.y - 2.0 * dy),
                pos2(c.x, c.y + 3.0 * dy),
            ],
            DIM,
            Stroke::NONE,
        ));
        resp
    }

    fn stem_dots(ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Stems").size(12.0).color(DIM));
            for k in 0..4 {
                let (rect, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.0, STEM[k]);
            }
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            let c = r.center();
            ui.painter().add(egui::Shape::convex_polygon(
                vec![pos2(c.x - 3.0, c.y - 1.5), pos2(c.x + 3.0, c.y - 1.5), pos2(c.x, c.y + 2.5)],
                DIM,
                Stroke::NONE,
            ));
        });
    }

    fn preset_segmented_pick(
        &self,
        ui: &mut egui::Ui,
        current: Preset,
        editable: bool,
        strip_w: f32,
    ) -> Option<Preset> {
        let mut picked = None;
        let n = Preset::ALL.len() as f32;
        let seg_w = ((strip_w - 6.0) / n).max(52.0);
        egui::Frame::none()
            .fill(CTRL_FILL)
            .rounding(9.0)
            .inner_margin(egui::Margin { left: 3.0, right: 3.0, top: 0.0, bottom: 0.0 })
            .show(ui, |ui| {
                ui.set_width(strip_w);
                ui.set_height(44.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for p in Preset::ALL {
                        let on = current == p;
                        let r = ui.add(
                            egui::Button::new(
                                egui::RichText::new(p.name())
                                    .size(14.0)
                                    .strong()
                                    .color(if on { TXT } else { DIM }),
                            )
                            .fill(if on { preset_seg_on() } else { C::TRANSPARENT })
                            .stroke(Stroke::NONE)
                            .rounding(9.0)
                            .min_size(vec2(seg_w, 44.0)),
                        );
                        if editable && r.clicked() && !on {
                            picked = Some(p);
                        }
                    }
                });
            });
        picked
    }

    fn transition_l1_keyline(&self, ui: &mut egui::Ui, o: usize, i: usize) {
        let (_, col, lab) = crate::automix::rate(&self.ao_item(o), &self.ao_item(i));
        let pct = (self.mix.tracks[i].bpm / self.mix.tracks[o].bpm - 1.0) * 100.0;
        ui.horizontal(|ui| {
            ui.set_height(22.0);
            chip(ui, self.mix.tracks[o].key.clone(), key_col(&self.mix.tracks[o].key));
            ui.label(egui::RichText::new("->").color(DIM));
            chip(ui, self.mix.tracks[i].key.clone(), key_col(&self.mix.tracks[i].key));
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 3.5, compat_col(col));
            ui.label(
                egui::RichText::new(format!("{lab} {:+.1}%", pct))
                    .size(11.5)
                    .color(DIM),
            );
        });
    }

    fn length_segmented_pick(&self, ui: &mut egui::Ui, bars: u32, editable: bool) -> Option<u32> {
        let mut picked = None;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Length").size(12.0).color(DIM));
            for b in [4u32, 8, 16, 32] {
                let on = bars == b;
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new(format!("{b}")).size(12.0).color(if on { TXT } else { DIM }))
                            .fill(if on { preset_seg_on() } else { C::TRANSPARENT })
                            .stroke(if on { Stroke::new(1.0, LINE_SOFT) } else { Stroke::NONE })
                            .min_size(vec2(32.0, 30.0)),
                    )
                    .clicked()
                    && editable
                    && !on
                {
                    picked = Some(b);
                }
            }
            ui.label(egui::RichText::new("bars").size(12.0).color(DIM));
        });
        picked
    }

    fn play_transition_button(&self, ui: &mut egui::Ui, compact: bool) -> egui::Response {
        let h = if compact { 32.0 } else { 50.0 };
        ui.add(
            egui::Button::new(egui::RichText::new("Play Transition").size(if compact { 13.0 } else { 15.0 }).strong().color(C::WHITE))
                .fill(FOCUS)
                .rounding(9.0)
                .min_size(vec2(if compact { 132.0 } else { 148.0 }, h)),
        )
    }

    fn transition_track_header(
        &mut self,
        ui: &mut egui::Ui,
        transitions: &[(usize, usize, f64, f64)],
        o: usize,
        i: usize,
        s: f64,
        e: f64,
        full: bool,
        choice: usize,
    ) {
        let ot_key = self.mix.tracks[o].key.clone();
        let ot_title = self.mix.tracks[o].title.clone();
        let it_key = self.mix.tracks[i].key.clone();
        let it_title = self.mix.tracks[i].title.clone();
        let (sc, col, lab) = crate::automix::rate(&self.ao_item(o), &self.ao_item(i));
        let pct = (self.mix.tracks[i].bpm / self.mix.tracks[o].bpm - 1.0) * 100.0;
        let _ = sc;
        ui.horizontal(|ui| {
            if full {
                if ui.small_button("<").clicked() && choice > 0 {
                    self.sel_in = Some(transitions[choice - 1].1);
                }
                ui.label(egui::RichText::new(format!("Transition {} of {}", choice + 1, transitions.len())).size(12.0).strong());
                if ui.small_button(">").clicked() && choice + 1 < transitions.len() {
                    self.sel_in = Some(transitions[choice + 1].1);
                }
                ui.add_space(6.0);
            }
            chip(ui, ot_key.clone(), key_col(&ot_key));
            ui.label(egui::RichText::new(&ot_title).size(12.0).strong());
            ui.label(egui::RichText::new("->").color(DIM));
            chip(ui, it_key.clone(), key_col(&it_key));
            ui.label(egui::RichText::new(&it_title).size(12.0).strong());
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 3.5, compat_col(col));
            ui.label(
                egui::RichText::new(format!("{lab} {:+.1}%", pct))
                    .size(11.5)
                    .color(DIM),
            );
            if full {
                let bar_lo = (s / 4.0).floor() + 1.0;
                let bar_hi = (e / 4.0).ceil();
                ui.label(
                    egui::RichText::new(format!(
                        "Bars {:.0}-{:.0} {}",
                        bar_lo,
                        bar_hi,
                        fmt_t((self.sec(e) - self.sec(s)).max(0.0))
                    ))
                    .size(11.0)
                    .color(DIM),
                );
                let locked = self.mix.tracks[i].trans.locked;
                if ui
                    .add(egui::Button::new(if locked { "🔒" } else { "🔓" }).frame(false))
                    .on_hover_text("Lock transition from arrangement edits")
                    .clicked()
                {
                    self.set_transition_protection(i, !locked);
                }
                for (side, label) in [(1, "A"), (3, "Both"), (2, "B")] {
                    let on = self.transition_audition.as_ref().is_some_and(|a| a.incoming == i && a.side == side);
                    if theme::seg_button(ui, label, on).clicked() {
                        if self.transition_audition.is_some() {
                            self.switch_transition_side(side);
                        } else {
                            self.start_transition_audition(i, side, self.transition_repeat);
                        }
                    }
                }
            }
        });
    }

    fn transition_compact_bar(&mut self, ui: &mut egui::Ui, i: usize, _o: usize, s: f64, e: f64, editable: bool) {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 40.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let preset = self.mix.tracks[i].trans.preset;
            egui::ComboBox::from_id_salt("tp_preset_menu")
                .width(100.0)
                .selected_text(preset.name())
                .show_ui(ui, |ui| {
                    for p in Preset::ALL {
                        if ui.selectable_label(preset == p, p.name()).clicked() && editable && preset != p {
                            self.snapshot();
                            let t = &mut self.mix.tracks[i].trans;
                            t.preset = p;
                            t.stems = match p {
                                Preset::BassSwap => {
                                    [StemMode::Crossfade, StemMode::Swap, StemMode::Crossfade, StemMode::Crossfade]
                                }
                                Preset::EchoOut => [StemMode::Swap; 4],
                                _ => [StemMode::Crossfade; 4],
                            };
                        }
                    }
                });
            let bars = ((e - s) / 4.0).round() as u32;
            egui::ComboBox::from_id_salt("tp_len_menu")
                .width(72.0)
                .selected_text(format!("{bars} bars"))
                .show_ui(ui, |ui| {
                    for b in [4u32, 8, 16, 32] {
                        if ui.selectable_label(bars == b, format!("{b} bars")).clicked() && !self.arrangement_locked() {
                            self.snapshot();
                            self.mix.shift_logical_transition(i, (e - s) - b as f64 * 4.0, true);
                        }
                    }
                });
            let mut ratio = self.mix.tracks[i].trans.ratio;
            let ratio_lbl = self.beat_ratio_label(i, ratio);
            egui::ComboBox::from_id_salt("tp_ratio_menu")
                .width(92.0)
                .selected_text(ratio_lbl)
                .show_ui(ui, |ui| {
                    for (k, (name, _)) in crate::model::RATIOS.iter().enumerate() {
                        ui.selectable_value(&mut ratio, k as u8, *name);
                    }
                });
            if ratio != self.mix.tracks[i].trans.ratio {
                self.snapshot();
                self.mix.tracks[i].trans.ratio = ratio;
                self.mix.sync_transition(i);
                self.mix.resolve_ratios();
            }
            let busy = self.beat_check.as_ref().is_some_and(|s| s.result.is_none());
            if ui
                .add_enabled(
                    !busy,
                    egui::Button::new(egui::RichText::new("Auto-align B").size(12.0).color(DIM)).frame(false),
                )
                .clicked()
            {
                self.request_beat_check(i, ui.ctx(), true);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.transition_audition.is_some() {
                    if ui.button("Stop").clicked() {
                        self.stop_transition_audition();
                    }
                }
                if self.play_transition_button(ui, true).clicked() {
                    self.start_transition_audition(i, 3, self.transition_repeat);
                }
                if self.trans_l3_open {
                    if ui.add(egui::Button::new("Stems").frame(false)).clicked() {
                        self.trans_l3_open = false;
                        self.trans_stems_open = true;
                    }
                } else if ui.add(egui::Button::new("Stems").frame(false)).clicked() {
                    self.trans_stems_open = true;
                }
            });
        });
    }

    fn transition_stem_mode_row(
        &mut self,
        ui: &mut egui::Ui,
        k: usize,
        editable: bool,
        stems: &mut [StemMode; 4],
    ) {
        let mode = stems[k];
        ui.horizontal(|ui| {
            ui.set_height(30.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.horizontal(|ui| {
                ui.set_width(64.0);
                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.5, STEM[k]);
                ui.label(egui::RichText::new(STEM_N[k]).size(16.0).color(TXT));
            });
            egui::Frame::none()
                .fill(CTRL_FILL)
                .rounding(6.0)
                .inner_margin(egui::Margin::symmetric(2.0, 0.0))
                .show(ui, |ui| {
                    ui.set_min_height(30.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 1.0;
                        for m in StemMode::ALL {
                            let on = mode == m;
                            let fill = if on { C::from_rgba_unmultiplied(70, 74, 86, 255) } else { C::TRANSPARENT };
                            let r = ui.add(
                                egui::Button::new(
                                    egui::RichText::new(m.name())
                                        .size(10.0)
                                        .color(if on { TXT } else { DIM }),
                                )
                                .fill(fill)
                                .stroke(Stroke::NONE)
                                .min_size(vec2(0.0, 26.0)),
                            );
                            if r.clicked() && editable && !on {
                                self.snapshot();
                                stems[k] = m;
                            }
                        }
                    });
                });
        });
    }

    fn transition_stems_grid(&mut self, ui: &mut egui::Ui, i: usize, editable: bool, stems_ready: bool) {
        let mut stems = self.mix.tracks[i].trans.stems;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.vertical(|ui| {
                ui.set_width(72.0);
                ui.label(egui::RichText::new("Stems").size(11.0).color(MUTED).strong());
                if stems_ready {
                    ui.label(egui::RichText::new("Ready").size(10.0).color(OK));
                }
            });
            let grid_w = (ui.available_width() - 82.0).max(200.0);
            let col_w = (grid_w - 10.0) / 2.0;
            ui.vertical(|ui| {
                ui.set_width(grid_w);
                ui.spacing_mut().item_spacing.y = 10.0;
                for row in [[0usize, 1], [2, 3]] {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for &k in &row {
                            ui.allocate_ui_with_layout(vec2(col_w, 30.0), egui::Layout::left_to_right(egui::Align::Center), |cell| {
                                self.transition_stem_mode_row(cell, k, editable, &mut stems);
                            });
                        }
                    });
                }
            });
        });
        if stems != self.mix.tracks[i].trans.stems {
            self.mix.tracks[i].trans.stems = stems;
        }
    }

    fn transition_l3_toolbar(&mut self, ui: &mut egui::Ui, i: usize, s: f64, e: f64, editable: bool) {
        ui.set_height(36.0);
        ui.horizontal(|ui| {
            let preset = self.mix.tracks[i].trans.preset;
            egui::ComboBox::from_id_salt("tp_l3_preset")
                .width(108.0)
                .selected_text(preset.name())
                .show_ui(ui, |ui| {
                    for p in Preset::ALL {
                        if ui.selectable_label(preset == p, p.name()).clicked() && editable && preset != p {
                            self.snapshot();
                            self.mix.tracks[i].trans.preset = p;
                        }
                    }
                });
            let bars = ((e - s) / 4.0).round() as u32;
            ui.label(egui::RichText::new(format!("{bars} bars")).size(12.0).color(TXT));
            ui.label(egui::RichText::new("Beat ratio").size(11.0).color(DIM));
            ui.label(egui::RichText::new(self.beat_ratio_label(i, self.mix.tracks[i].trans.ratio)).size(12.0).color(TXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                let c = r.center();
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![pos2(c.x - 3.0, c.y - 1.5), pos2(c.x + 3.0, c.y - 1.5), pos2(c.x, c.y + 2.5)],
                    DIM,
                    Stroke::NONE,
                ));
                ui.label(egui::RichText::new("Stems").size(12.0).color(DIM));
                for k in (0..4).rev() {
                    let (rect, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 3.0, STEM[k]);
                }
            });
        });
    }

    pub(super) fn transition_tab_panel(&mut self, ui: &mut egui::Ui) {
        TRANSITION_PANEL_DRAWS.fetch_add(1, Ordering::Relaxed);
        self.sync_transition_ui_from_timeline();
        let transitions = self.mix.logical_transitions();
        if transitions.is_empty() {
            ui.label("No transition yet. Add two overlapping tracks.");
            return;
        }
        let choice = self.sel_in.and_then(|ix| transitions.iter().position(|x| x.1 == ix)).unwrap_or(0);
        let (o, i, s, e) = transitions[choice];
        if self.transition_audition.as_ref().is_some_and(|a| a.incoming != i) {
            self.stop_transition_audition();
        }
        self.sel_in = Some(i);
        let editable = !self.lock && !self.mix.tracks[i].trans.locked;
        let stems_ready = [o, i].iter().all(|ti| self.stems.contains_key(&self.mix.tracks[*ti].path));
        let panel_h = if self.trans_l3_open {
            H_L3
        } else if self.trans_stems_open {
            H_L2
        } else {
            H_L1
        };
        ui.set_min_height(panel_h);
        ui.set_max_height(panel_h);

        const L2_GRID_H: f32 = 70.0;
        const L2_BAR_GAP: f32 = 10.0;
        let v_pad = if self.trans_stems_open { 10.0 } else { 12.0 };
        egui::Frame::none()
            .inner_margin(egui::Margin {
                left: 0.0,
                right: 0.0,
                top: v_pad,
                bottom: v_pad,
            })
            .show(ui, |ui| {
                ui.set_max_height(panel_h - v_pad * 2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            if self.trans_l3_open {
                let col_w = (ui.available_width() - 18.0) / 4.0;
                let bar_w = ui.available_width();
                ui.allocate_ui_with_layout(vec2(bar_w, 36.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if ui.small_button("<").clicked() && choice > 0 {
                        self.sel_in = Some(transitions[choice - 1].1);
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "Transition {} of {} · {} → {}",
                            choice + 1,
                            transitions.len(),
                            self.mix.tracks[o].title,
                            self.mix.tracks[i].title
                        ))
                        .size(12.0)
                        .strong(),
                    );
                    if ui.small_button(">").clicked() && choice + 1 < transitions.len() {
                        self.sel_in = Some(transitions[choice + 1].1);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.transition_audition.is_some() && ui.button("Stop").clicked() {
                            self.stop_transition_audition();
                        }
                        if self.play_transition_button(ui, true).clicked() {
                            self.start_transition_audition(i, 3, self.transition_repeat);
                        }
                        if theme::seg_button(ui, "Both", self.transition_audition.as_ref().is_some_and(|a| a.side == 3)).clicked() {
                            if self.transition_audition.is_some() {
                                self.switch_transition_side(3);
                            } else {
                                self.start_transition_audition(i, 3, self.transition_repeat);
                            }
                        }
                        let locked = self.mix.tracks[i].trans.locked;
                        if ui
                            .add(egui::Button::new(if locked { "🔒" } else { "🔓" }).frame(false))
                            .on_hover_text("Lock transition")
                            .clicked()
                        {
                            self.set_transition_protection(i, !locked);
                        }
                        if self.paint_chevron(ui, true).on_hover_text("Level 2").clicked() {
                            self.trans_l3_open = false;
                            self.trans_curves_open = false;
                        }
                    });
                });
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(vec2(bar_w, 36.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    self.transition_l3_toolbar(ui, i, s, e, editable);
                });
                ui.add_space(8.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (title, body) in [
                        ("OVERLAP", 0usize),
                        ("BEATMATCH", 1),
                        ("HARMONY", 2),
                        ("VOLUME AUTOMATION", 3),
                    ] {
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            ui.label(egui::RichText::new(title).size(10.0).color(MUTED).strong());
                            match body {
                                0 => {
                                    self.transition_gain_row(ui, o, "Gain A");
                                    self.transition_gain_row(ui, i, "Gain B");
                                    let mut prot = self.mix.tracks[i].trans.locked;
                                    if ui.checkbox(&mut prot, "Protect").changed() {
                                        self.set_transition_protection(i, prot);
                                    }
                                }
                                1 => {
                                    self.beatmatch_ui(ui, false);
                                    ui.horizontal(|ui| {
                                        if ui.link("Compare").clicked() {
                                            self.open_comparison(i);
                                        }
                                        if ui.link("Beatgrid B").clicked() {
                                            self.sel = Some(i);
                                            self.tab = Tab::Grid;
                                        }
                                        if ui.link("Zoom to Overlap").clicked() {
                                            self.scroll = s - 4.0;
                                            self.ppb =
                                                (self.timeline_rect.width() / (e - s + 8.0) as f32).clamp(2.0, 32.0);
                                            self.follow = false;
                                            self.seek((s + e) * 0.5);
                                        }
                                    });
                                }
                                2 => self.harmony_ui(ui, o, i),
                                _ => {
                                    egui::Frame::none()
                                        .fill(CTRL_FILL)
                                        .rounding(6.0)
                                        .inner_margin(egui::Margin::symmetric(3.0, 1.0))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.selectable_value(&mut self.tc_side, 0, "Outgoing");
                                                ui.selectable_value(&mut self.tc_side, 1, "Incoming");
                                            });
                                        });
                                    ui.horizontal(|ui| {
                                        if ui.link("Reset to preset").clicked() {
                                            self.snapshot();
                                            let t = &mut self.mix.tracks[i].trans;
                                            t.curve_out.clear();
                                            t.curve_in.clear();
                                        }
                                        if ui.link("Reset Curves").clicked() {
                                            self.snapshot();
                                            let t = &mut self.mix.tracks[i].trans;
                                            t.curve_out.clear();
                                            t.curve_in.clear();
                                        }
                                        if ui.link("Close curves").clicked() {
                                            self.trans_curves_open = false;
                                        }
                                    });
                                }
                            }
                        });
                    }
                });
            } else if self.trans_stems_open {
                self.transition_compact_bar(ui, i, o, s, e, editable);
                ui.add_space(L2_BAR_GAP);
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), L2_GRID_H),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_max_height(L2_GRID_H);
                        self.transition_stems_grid(ui, i, editable, stems_ready);
                    },
                );
            } else {
                let preset = self.mix.tracks[i].trans.preset;
                let play_w = 152.0;
                self.transition_l1_keyline(ui, o, i);
                ui.horizontal(|ui| {
                    ui.set_height(44.0);
                    let strip_w = (ui.available_width() - play_w - 6.0).max(200.0);
                    ui.scope(|ui| {
                        ui.set_width(strip_w);
                        if let Some(p) = self.preset_segmented_pick(ui, preset, editable, strip_w) {
                            self.snapshot();
                            let t = &mut self.mix.tracks[i].trans;
                            t.preset = p;
                            t.stems = match p {
                                Preset::BassSwap => {
                                    [StemMode::Crossfade, StemMode::Swap, StemMode::Crossfade, StemMode::Crossfade]
                                }
                                Preset::EchoOut => [StemMode::Swap; 4],
                                _ => [StemMode::Crossfade; 4],
                            };
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.transition_audition.is_some() {
                            if ui.button("Stop").clicked() {
                                self.stop_transition_audition();
                            }
                        }
                        if self.paint_chevron(ui, false).on_hover_text("Level 3").clicked() {
                            self.trans_l3_open = true;
                            self.trans_stems_open = false;
                            self.trans_curves_open = true;
                        }
                        if self.play_transition_button(ui, false).clicked() {
                            self.start_transition_audition(i, 3, self.transition_repeat);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.set_height(30.0);
                    let bars = ((e - s) / 4.0).round() as u32;
                    if let Some(b) = self.length_segmented_pick(ui, bars, !self.arrangement_locked()) {
                        self.snapshot();
                        self.mix.shift_logical_transition(i, (e - s) - b as f64 * 4.0, true);
                    }
                    ui.add_space(8.0);
                    let mut ratio = self.mix.tracks[i].trans.ratio;
                    ui.label(egui::RichText::new("Beat ratio").size(12.0).color(DIM));
                    egui::ComboBox::from_id_salt("tp_ratio_l1")
                        .width(112.0)
                        .selected_text(self.beat_ratio_label(i, ratio))
                        .show_ui(ui, |ui| {
                            for (k, (name, _)) in crate::model::RATIOS.iter().enumerate() {
                                ui.selectable_value(&mut ratio, k as u8, *name);
                            }
                        });
                    if ratio != self.mix.tracks[i].trans.ratio {
                        self.snapshot();
                        self.mix.tracks[i].trans.ratio = ratio;
                        self.mix.sync_transition(i);
                        self.mix.resolve_ratios();
                    }
                    let busy = self.beat_check.as_ref().is_some_and(|s| s.result.is_none());
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(egui::RichText::new("Auto-align B").size(12.0).color(DIM)).frame(false),
                        )
                        .clicked()
                    {
                        self.request_beat_check(i, ui.ctx(), true);
                    }
                    let stems_row = ui
                        .horizontal(|ui| {
                            ui.label(egui::RichText::new("Stems").size(12.0).color(TXT));
                            for k in 0..4 {
                                let (rect, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                                ui.painter().circle_filled(rect.center(), 3.0, STEM[k]);
                            }
                            let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                            let c = r.center();
                            ui.painter().add(egui::Shape::convex_polygon(
                                vec![pos2(c.x - 3.0, c.y - 1.0), pos2(c.x + 3.0, c.y - 1.0), pos2(c.x, c.y + 2.5)],
                                DIM,
                                Stroke::NONE,
                            ));
                        })
                        .response;
                    if stems_row.clicked() {
                        self.trans_stems_open = true;
                        self.trans_l3_open = false;
                    }
                    stems_row.on_hover_text("Open stem mix (level 2)");
                });
            }
        });
        });
        let measured = ui.min_rect().height().clamp(H_L1, panel_h);
        TRANSITION_PANEL_MEASURED_H.store((measured * 10.0) as u32, Ordering::Relaxed);
        self.mix.sync_transition(i);
    }

    pub(super) fn transition_panel_measured_height(&self) -> f32 {
        TRANSITION_PANEL_MEASURED_H.load(Ordering::Relaxed) as f32 / 10.0
    }

    pub(super) fn should_draw_transition_overlap_curves(&self) -> bool {
        self.tab == Tab::Transition && (self.trans_l3_open || self.trans_curves_open || self.trans_stems_open)
    }
}