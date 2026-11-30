//! Processed transition audition: temporary snapshot filtering, never project edits.
use super::*;

pub(super) struct Audition {
    pub(super) incoming: usize,
    pub(super) side: u8,
    from: f64,
    to: f64,
    repeat: bool,
    stamp: Vec<u64>,
    restore_loop: Option<(f64, f64)>,
    restore_loop_on: bool,
}
impl App {
    pub(super) fn arrangement_locked(&self) -> bool {
        self.lock || self.mix.has_transition_locks()
    }
    pub(super) fn set_transition_protection(&mut self, i: usize, locked: bool) {
        if self.mix.tracks.get(i).is_none_or(|t| t.trans.locked == locked) {
            return;
        }
        self.snapshot();
        self.mix.tracks[i].trans.locked = locked;
        self.mix.sync_transition(i);
        self.drag = None;
        self.tl_drag = None;
        self.grid_drag = None;
        self.bm_drag = None;
        self.tc_drag = None;
        self.status = if locked {
            "Transition protected. Unlock protected transitions to move, cut or reorder the arrangement.".into()
        } else {
            "Transition unlocked. Undo: Ctrl+Z.".into()
        };
    }
    pub(super) fn transition_source_ranges(&self, incoming: usize, side: usize) -> Vec<(f64, f64, f64, f64)> {
        let Some((_, _, s, e)) = self.mix.logical_transitions().into_iter().find(|x| x.1 == incoming) else {
            return vec![];
        };
        let Some(members) = self.transition_members(incoming) else {
            return vec![];
        };
        let mut ranges = vec![];
        for &i in &members[side.min(1)] {
            let t = &self.mix.tracks[i];
            let g = t.grid();
            let lo = s.max(t.vis_start(0.0));
            let hi = e.min(t.end(0.0));
            if hi <= lo {
                continue;
            }
            let mut points = vec![lo];
            points.extend(g.cuts().filter(|b| *b > lo && *b < hi));
            points.push(hi);
            for w in points.windows(2) {
                let at = (w[0] + w[1]) * 0.5;
                ranges.push((w[0], w[1], g.region_sec(w[0], at), g.region_sec(w[1], at)));
            }
        }
        ranges.sort_by(|a, b| a.0.total_cmp(&b.0));
        ranges
    }
    pub(super) fn start_transition_audition(&mut self, i: usize, side: u8, repeat: bool) {
        let Some((_, _, s, e)) = self.mix.logical_transitions().into_iter().find(|x| x.1 == i) else {
            return;
        };
        let Some(stamp) = self.alignment_stamp(i) else {
            self.status = "Load both source tracks before listening.".into();
            return;
        };
        if self
            .transition_members(i)
            .is_none_or(|g| g.iter().flatten().any(|k| !self.store.contains_key(&self.mix.tracks[*k].path)))
        {
            self.status = "Load every source fragment before listening.".into();
            return;
        }
        self.stop_listen();
        self.stop_comparison();
        self.stop_transition_audition();
        let from = (s - self.transition_pre as f64 * 4.0).max(0.0);
        let to = (e + self.transition_post as f64 * 4.0).min(self.mix.length_beats());
        if to <= from {
            return;
        }
        self.transition_audition = Some(Audition {
            incoming: i,
            side: side.clamp(1, 3),
            from,
            to,
            repeat,
            stamp,
            restore_loop: self.active_loop,
            restore_loop_on: self.loop_on,
        });
        self.loop_on = repeat;
        self.set_loop(if repeat { Some((from, to)) } else { None });
        let _ = self.out.snapshot(Arc::new(self.build_playback_snap()));
        self.seek(from);
        let _ = self.out.tx.send(Cmd::Play(true));
    }
    pub(super) fn switch_transition_side(&mut self, side: u8) {
        if let Some(a) = &mut self.transition_audition {
            a.side = side.clamp(1, 3);
            let _ = self.out.snapshot(Arc::new(self.build_playback_snap()));
        }
    }
    pub(super) fn stop_transition_audition(&mut self) {
        if let Some(a) = self.transition_audition.take() {
            let _ = self.out.tx.send(Cmd::Play(false));
            self.loop_on = a.restore_loop_on;
            self.set_loop(a.restore_loop);
            let _ = self.out.snapshot(Arc::new(self.build_snap()));
        }
    }
    pub(super) fn validate_transition_audition(&mut self) {
        if let Some(a) = &self.transition_audition {
            if self.tab != Tab::Transition
                || self.sel_in != Some(a.incoming)
                || self.alignment_stamp(a.incoming).as_ref() != Some(&a.stamp)
                || (!a.repeat && self.beat() >= a.to)
                || self.beat() < a.from - 0.001
            {
                self.stop_transition_audition();
            }
        }
    }
    pub(super) fn filter_transition_audition(&self, snap: &mut Snap) {
        let Some(a) = &self.transition_audition else { return; };
        if self.tab != Tab::Transition || self.alignment_stamp(a.incoming).as_ref() != Some(&a.stamp) {
            return;
        }
        let Some(members) = self.transition_members(a.incoming) else { return; };
        let mut loaded = 0;
        for (i, t) in self.mix.tracks.iter().enumerate() {
            if !self.store.contains_key(&t.path) {
                continue;
            }
            if !members.iter().flatten().any(|k| *k == i) {
                snap.tracks[loaded].vis = snap.tracks[loaded].end;
            }
            loaded += 1;
        }
        for d in 0..4 {
            let allowed = members.iter().enumerate().any(|(side, group)| {
                (a.side == 3 || a.side == side as u8 + 1) && group.iter().any(|i| self.mix.tracks[*i].lane == d)
            });
            snap.decks[d].mute = !allowed;
            snap.decks[d].solo = false;
        }
    }
    fn transition_header(
        &mut self,
        ui: &mut egui::Ui,
        choice: usize,
        transitions: &[(usize, usize, f64, f64)],
        o: usize,
        i: usize,
        s: f64,
        e: f64,
    ) {
        let ot_key = self.mix.tracks[o].key.clone();
        let ot_title = self.mix.tracks[o].title.clone();
        let ot_bpm = self.mix.tracks[o].bpm;
        let it_key = self.mix.tracks[i].key.clone();
        let it_title = self.mix.tracks[i].title.clone();
        let it_bpm = self.mix.tracks[i].bpm;
        let (sc, col, lab) = crate::automix::rate(&self.ao_item(o), &self.ao_item(i));
        let pct = (it_bpm / ot_bpm - 1.0) * 100.0;
        let bar_lo = (s / 4.0).floor() + 1.0;
        let bar_hi = (e / 4.0).ceil();
        let dur_s = self.sec(e) - self.sec(s);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("Transition {} of {}", choice + 1, transitions.len())).size(13.0).strong());
            if ui.add_enabled(choice > 0, egui::Button::new("‹").small()).clicked() {
                self.sel_in = Some(transitions[choice - 1].1);
            }
            if ui
                .add_enabled(choice + 1 < transitions.len(), egui::Button::new("›").small())
                .clicked()
            {
                self.sel_in = Some(transitions[choice + 1].1);
            }
            ui.add_space(6.0);
            chip(ui, ot_key.clone(), key_col(&ot_key));
            ui.label(egui::RichText::new(&ot_title).size(12.0).strong());
            ui.label(egui::RichText::new("->").color(DIM));
            chip(ui, it_key.clone(), key_col(&it_key));
            ui.label(egui::RichText::new(&it_title).size(12.0).strong());
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 3.5, compat_col(col));
            ui.label(
                egui::RichText::new(format!(
                    "{lab} {:+.1}% · Bars {:.0}–{:.0} · {}",
                    pct,
                    bar_lo,
                    bar_hi,
                    fmt_t(dur_s.max(0.0))
                ))
                .size(11.5)
                .color(DIM),
            );
            let _ = sc;
            ui.add_space(8.0);
            let locked = self.mix.tracks[i].trans.locked;
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(if locked { "🔒" } else { "🔓" }).size(13.0))
                        .fill(C::TRANSPARENT)
                        .frame(false),
                )
                .on_hover_text("Lock transition from arrangement edits")
                .clicked()
            {
                self.set_transition_protection(i, !locked);
            }
            for (side, label) in [(1, "A"), (3, "Both"), (2, "B")] {
                let on = self.transition_audition.as_ref().is_some_and(|a| a.incoming == i && a.side == side);
                if theme::seg_button(ui, label, on)
                    .on_hover_text("Monitor processed transition on this side")
                    .clicked()
                {
                    if self.transition_audition.is_some() {
                        self.switch_transition_side(side);
                    } else {
                        self.start_transition_audition(i, side, self.transition_repeat);
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("Play Transition").color(TXT))
                            .fill(FOCUS)
                            .min_size(egui::vec2(128.0, 28.0)),
                    )
                    .on_hover_text("Audition the processed overlap")
                    .clicked()
                {
                    self.start_transition_audition(i, 3, self.transition_repeat);
                }
                if self.transition_audition.is_some() && ui.button("Stop").clicked() {
                    self.stop_transition_audition();
                }
            });
        });
        ui.add_space(4.0);
    }
    pub(super) fn transition_tab(&mut self, ui: &mut egui::Ui) {
        if self.mix.logical_transitions().is_empty() {
            ui.label("No transition yet. Add two overlapping tracks.");
            if self.mix.has_transition_locks() && ui.button("Unlock all transitions").clicked() {
                self.snapshot();
                for t in &mut self.mix.tracks {
                    t.trans.locked = false;
                }
            }
            return;
        }
        self.transition_tab_panel(ui);
    }
}