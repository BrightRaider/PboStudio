//! What the window does on behalf of the person: the shortcuts, the checks of the setup, writing the values, the
//! campaign's next step as a plan, and the two small windows (the BIOS list, Driver & Engines). What is drawn is in
//! the files beside this one; the decisions are in `pbo-core` and the work is `commands`.

use super::*;
use pbo_core::auto;
use pbo_core::campaign::{self, Action};
use pbo_core::estimate as est;
use pbo_core::tuner::Mode;
use pbo_ui::widgets as w;

/// What the Auto tab shows: the next step of the campaign and what is left of it, at each intensity.
pub(super) struct CampaignView {
    pub step: campaign::NextStep,
    pub phase: i32,
    /// What is left at the intensity that is chosen.
    pub estimate: est::Estimate,
    /// What is left at each intensity, worst case, in minutes: the numbers on the three tiles.
    pub by_intensity: Vec<(Intensity, f64)>,
    pub fresh: bool,
}

impl App {
    pub(super) fn shortcuts(&mut self, ctx: &egui::Context) {
        let (f5, ctrl_s, ctrl_l, escape) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::F5),
                i.modifiers.command && i.key_pressed(egui::Key::S),
                i.modifiers.command && i.key_pressed(egui::Key::L),
                i.key_pressed(egui::Key::Escape),
            )
        });
        // Escape closes the small windows.
        if escape {
            self.show_setup = false;
            self.show_bios = false;
        }
        if f5 {
            if Controls::of(&self.state).can_stop {
                self.stop_run();
            } else if Controls::of(&self.state).can_start && self.has_cores() {
                self.start_or_go_on_now();
            }
        }
        if ctrl_s {
            self.apply_pending();
        }
        if ctrl_l {
            self.lang = if self.lang == Lang::De {
                Lang::En
            } else {
                Lang::De
            };
        }
    }

    /// The score of the setup: the driver, the test programs. Not the readiness list: that is about a night, this is
    /// about whether the program can work at all.
    pub(super) fn health(&self) -> (u32, Vec<&'static str>) {
        let mut score = 100u32;
        let mut missing = Vec::new();
        if !self.driver_present() {
            score -= 40;
            missing.push("PawnIO");
        }
        if !self.engine_found {
            score -= 30;
            missing.push("Prime95");
        }
        if !self.ycruncher_found {
            score -= 30;
            missing.push("y-cruncher");
        }
        (score, missing)
    }

    /// Without rights the window has nothing to show: a single, plain invitation to give it some.
    pub(super) fn no_access_card(&mut self, ui_: &mut egui::Ui) {
        // Without the driver the rights would not help either: that comes first.
        if !self.driver_present() || (self.setup_busy.is_some() && self.machine_error.is_some()) {
            self.first_start_card(ui_);
            return;
        }
        let dark = self.dark;
        let p = ui::palette(dark);
        let lang = self.lang;
        let t = move |k: Key| text::tr(lang, k);
        let mut start_helper = false;
        let waiting = self.waiting_for_helper.is_some();
        let err = self.machine_error.clone();
        let height = ui_.available_height();
        let surface = ui::Surface {
            margin: 24.0,
            ..ui::Surface::raised(dark)
        };
        ui::surface(ui_, dark, surface, |ui_| {
            ui_.set_min_height(height - 48.0);
            ui_.vertical_centered(|ui_| {
                ui_.add_space(((height - 48.0 - 330.0) / 2.0).max(8.0));
                w::lock(ui_, dark, 60.0);
                ui_.add_space(14.0);
                ui_.label(
                    egui::RichText::new(t(if err.is_some() {
                        Key::NoProcessorTitle
                    } else {
                        Key::NotElevatedTitle
                    }))
                    .size(22.0)
                    .strong(),
                );
                ui_.add_space(4.0);
                ui_.allocate_ui_with_layout(
                    egui::Vec2::new(480.0_f32.min(ui_.available_width()), 10.0),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui_| {
                        if let Some(e) = &err {
                            ui_.colored_label(p.danger, e);
                        } else {
                            ui_.add(
                                egui::Label::new(egui::RichText::new(t(Key::NotElevatedBody)))
                                    .wrap(),
                            );
                            ui_.add_space(4.0);
                            ui_.add(
                                egui::Label::new(
                                    egui::RichText::new(t(Key::HelperHint))
                                        .size(ui::TEXT_SMALL)
                                        .color(p.muted),
                                )
                                .wrap(),
                            );
                        }
                    },
                );
                if err.is_none() {
                    ui_.add_space(14.0);
                    ui_.allocate_ui_with_layout(
                        egui::Vec2::new(300.0, 52.0),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui_| {
                            if w::big_button(
                                ui_,
                                dark,
                                t(Key::StartHelper),
                                w::ButtonStyle::Accent,
                                !waiting,
                            )
                            .clicked()
                            {
                                start_helper = true;
                            }
                        },
                    );
                    if w::button(
                        ui_,
                        dark,
                        t(Key::RestartElevated),
                        w::ButtonStyle::Quiet,
                        true,
                    )
                    .clicked()
                        && os::relaunch_elevated()
                    {
                        std::process::exit(0);
                    }
                    if waiting {
                        ui_.add_space(6.0);
                        ui_.label(egui::RichText::new(t(Key::HelperWaiting)).color(p.accent));
                    }
                }
            });
        });
        if start_helper && os::relaunch_elevated_with(&format!("helper --pipe {WINDOW_PIPE}")) {
            self.waiting_for_helper = Some(Instant::now());
            self.started_helper = true;
        }
    }

    /// Writes every changed value through the checked path and says what the processor holds afterwards.
    pub(super) fn apply_pending(&mut self) {
        // Not under a run, whichever way it was asked for (the button is off then, the shortcut is not).
        if !Controls::of(&self.state).can_edit_plan {
            return;
        }
        if self.edit.is_empty() {
            let msg = text::tr(self.lang, Key::NothingToApply);
            self.say_toast(msg);
            return;
        }
        let edits: Vec<(usize, i32)> = self.edit.iter().map(|(c, v)| (*c, *v)).collect();
        let mut last = String::new();
        let mut all_stuck = true;
        for (core, value) in edits {
            match self.write_core(core, value) {
                Ok(held) => {
                    all_stuck &= held == value;
                    last = text::core_set_result(self.lang, core, value, held);
                }
                Err(e) => {
                    all_stuck = false;
                    last = e;
                }
            }
        }
        self.edit.clear();
        self.refresh();
        let msg = if all_stuck {
            text::tr(self.lang, Key::PendingApplied).to_string()
        } else {
            last
        };
        self.say_toast(&msg);
    }

    /// One value, written through the helper or directly. A family nobody has checked proves the write path first.
    pub(super) fn write_core(&mut self, core: usize, value: i32) -> Result<i32, String> {
        if self.is_preview() {
            return Err("a preview writes nothing".to_string());
        }
        if let Some(link) = &self.link {
            return link.set(core, value);
        }
        let Some(m) = &self.machine else {
            return Err(text::tr(self.lang, Key::NotElevatedTitle).to_string());
        };
        let Some(_lock) = os::RunLock::acquire() else {
            return Err(commands::ALREADY_TESTING.to_string());
        };
        if pbo_core::families::needs_selftest(&m.family) {
            match m.selftest(core) {
                Ok((a, b)) if a == b => {}
                _ => return Err(text::tr(self.lang, Key::InfoSelftestFailed).to_string()),
            }
        }
        m.set_margin(core, value)
    }

    /// "On every Windows start": the values as they are now become the profile, and the logon task applies it.
    /// Whether the machine carries Auto on by itself after a crash. It is the logon task that does it, so turning it on
    /// makes the task (with `--continue`), and turning it off makes a task that exists plain again.
    pub(super) fn set_continue_after_crash(&mut self, on: bool) {
        if self.is_preview() {
            return;
        }
        if !on && !self.logon_task {
            self.logon_continue = false;
            return;
        }
        self.logon_continue = on;
        // Without values to set at every start the task has nothing left to do.
        let remove = !on && !self.logon_profile;
        let (tx, rx) = mpsc::channel();
        self.setup_busy = Some(rx);
        let failed = self.t(Key::LogonTaskFailed).to_string();
        let args: Vec<String> = if on {
            vec!["on".to_string(), "--continue".to_string()]
        } else if remove {
            vec!["off".to_string()]
        } else {
            vec!["on".to_string()]
        };
        std::thread::spawn(move || {
            let code = commands::autostart(&args);
            let _ = tx.send(if code == 0 { Ok(()) } else { Err(failed) });
        });
    }

    pub(super) fn set_every_start(&mut self, on: bool) {
        if self.is_preview() {
            return;
        }
        if on {
            let t = os::local_time();
            let at = format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
                t.year, t.month, t.day, t.hour, t.minute, t.second
            );
            if let Some(i) = &self.info {
                let _ = self.store.save_profile(&i.brand, &self.held, &at);
            }
        } else {
            self.store.set_profile_aside();
        }
        self.logon_profile = on;
        let (tx, rx) = mpsc::channel();
        self.setup_busy = Some(rx);
        let failed = self.t(Key::LogonTaskFailed).to_string();
        // The task is made anew: what it does after a crash stays as it was chosen, also when the values are no longer set.
        let stays = on || self.logon_continue;
        let mut args = vec![if stays { "on" } else { "off" }.to_string()];
        if self.logon_continue {
            args.push("--continue".to_string());
        }
        std::thread::spawn(move || {
            let code = commands::autostart(&args);
            let _ = tx.send(if code == 0 { Ok(()) } else { Err(failed) });
        });
    }

    /// The steps of the search Auto makes: the person's own, or those of the intensity.
    pub(super) fn auto_search(&self) -> Search {
        match self.auto_step {
            Some(n) => Search::stepping(n),
            None => match self.intensity.preselected_mode() {
                Mode::Coarse => Search::Coarse,
                Mode::Fine => Search::Fine,
                Mode::Steps(n) => Search::stepping(n as u32),
            },
        }
    }

    /// Where the search of a core that holds nothing begins: the person's choice, or what the processor family suggests.
    pub(super) fn effective_start(&self) -> i32 {
        if self.plan.start > 0 {
            -(self.plan.start as i32)
        } else {
            self.info.as_ref().map_or(-15, |i| i.suggested_start)
        }
    }

    pub(super) fn campaign_view(&self) -> Option<CampaignView> {
        let info = self.info.as_ref()?;
        let cores: Vec<u32> = if self.has_cores() {
            self.plan
                .cores_or_all(info.cores)
                .into_iter()
                .map(|c| c as u32)
                .collect()
        } else {
            // Nothing is chosen: nothing is to be done, and it takes no time.
            Vec::new()
        };
        let held: BTreeMap<u32, i32> = self
            .held
            .iter()
            .enumerate()
            .map(|(c, v)| (c as u32, *v))
            .collect();
        let driver_ready = self.info.is_some();
        let headroom = pbo_core::tuner::Headroom::new(
            self.plan.guardband,
            [info.best, info.second]
                .into_iter()
                .flatten()
                .map(|c| c as u32),
        );
        let step = campaign::recommend(
            &cores,
            &held,
            &self.knowledge,
            info.deepest,
            driver_ready,
            self.engine_found && self.ycruncher_found,
            &headroom,
            self.auto_search()
                .step_size()
                .map_or(pbo_core::auto::PRESELECTED_STEP, |n| n as i32),
        );
        let phase = step.stage.phase_number();
        let left = |intensity: Intensity| {
            // The steps the person chose, or those of the intensity; and the safety the plan holds.
            let mode = self
                .auto_step
                .and_then(|n| Search::stepping(n).mode())
                .unwrap_or_else(|| intensity.preselected_mode());
            auto::estimate_with(
                intensity,
                mode,
                &cores,
                &held,
                &self.knowledge,
                info.deepest,
                &headroom,
                phase.max(1),
                self.effective_start(),
            )
        };
        let by_intensity = Intensity::ALL
            .into_iter()
            .map(|i| (i, left(i).total_minutes))
            .collect();
        let estimate = left(self.intensity);
        let fresh = self.knowledge.values().all(|k| k.best_passed.is_none());
        Some(CampaignView {
            step,
            phase,
            estimate,
            by_intensity,
            fresh,
        })
    }

    /// Says how Auto was started, in a file that is there only while the run is: a crash leaves it behind, and that is what
    /// lets `pbo resume --continue` carry the campaign on by itself after the machine has come back (see `autorun.rs`).
    fn write_auto_marker(&self) {
        if self.is_preview() || !self.has_cores() {
            return;
        }
        let default_step = pbo_core::tuner::step_size(self.intensity.preselected_mode()) as u32;
        let step = self.auto_search().step_size().unwrap_or(default_step);
        let mut args = vec![
            "--intensity".to_string(),
            self.intensity.id().to_string(),
            "--step".to_string(),
            step.to_string(),
            "--guardband".to_string(),
            self.plan.guardband.to_string(),
        ];
        match self.at_the_end {
            AtTheEnd::Nothing => {}
            AtTheEnd::KeepProving => args.push("--keep-proving".to_string()),
            AtTheEnd::ShutDown => args.push("--shutdown".to_string()),
        }
        if self.plan.start > 0 {
            args.push("--start".to_string());
            args.push(self.plan.start.to_string());
        }
        if !self.plan.cores.is_empty() {
            let list: Vec<String> = self.plan.cores.iter().map(|c| c.to_string()).collect();
            args.push("--cores".to_string());
            args.push(list.join(","));
        }
        // The same way as `pbo auto`: the folder is made first (on a fresh machine it is not there yet).
        crate::autorun::write_marker(&self.store, &args);
    }

    /// The start button of Auto: while the window counts down after a crash it goes on now (the same carried-on Auto, without
    /// the rest of the wait); otherwise the next step of the campaign.
    pub(super) fn start_or_go_on_now(&mut self) {
        if self.pending_continue.is_some() {
            self.continue_deadline = Some(Instant::now());
        } else {
            // Auto goes through its steps by itself, to the end or until the person stops it.
            self.begin_auto();
        }
    }

    /// The next step of the campaign as a plan: the profile of that step, on the cores it names.
    pub(super) fn start_auto(&mut self) {
        let Some(view) = self.campaign_view() else {
            return;
        };
        if view.step.action == Action::OpenSetup {
            self.show_setup = true;
            return;
        }
        if !self.has_cores() {
            return;
        }
        let mut base = self.plan.clone();
        base.search = self.auto_search();
        let round = if view.step.stage == campaign::Stage::Confirm && !self.is_preview() {
            crate::around::next_proof_round(&self.store)
        } else {
            0
        };
        let Some(plan) = Plan::campaign_step(&view.step, &base, self.intensity, round) else {
            return;
        };
        // The run view calls the phase its step.
        self.next_phase = view.phase.max(1) as u32;
        self.write_auto_marker();
        self.start_with(plan);
    }

    /// After a crash, while Auto is about to go on by itself: how long, and the way to stop it.
    pub(super) fn continue_strip(&mut self, ui_: &mut egui::Ui) {
        let Some(left) = self.continue_seconds_left() else {
            return;
        };
        let dark = self.dark;
        let p = ui::palette(dark);
        let lang = self.lang;
        let t = move |k: Key| text::tr(lang, k);
        let mut stop = false;
        let surface = ui::Surface {
            margin: 12.0,
            ..ui::Surface::inset(dark).tinted(p.accent, 0.16)
        };
        ui::surface(ui_, dark, surface, |ui_| {
            ui_.label(
                egui::RichText::new(format!("{} {left} s", t(Key::AutoContinueIn)))
                    .strong()
                    .color(p.accent),
            );
            ui_.label(
                egui::RichText::new(t(Key::AutoContinueBody))
                    .size(ui::TEXT_SMALL)
                    .color(p.muted),
            );
            ui_.add_space(2.0);
            if w::button(
                ui_,
                dark,
                t(Key::AutoContinueStop),
                w::ButtonStyle::Quiet,
                true,
            )
            .clicked()
            {
                stop = true;
            }
        });
        if stop {
            self.cancel_continuation();
        }
    }

    pub(super) fn interrupted_strip(&mut self, ui_: &mut egui::Ui) {
        let dark = self.dark;
        let p = ui::palette(dark);
        let lang = self.lang;
        let t = move |k: Key| text::tr(lang, k);
        let busy = self.restore_busy.is_some();
        let mut restore = false;
        let surface = ui::Surface {
            margin: 12.0,
            ..ui::Surface::inset(dark).tinted(p.accent, 0.16)
        };
        ui::surface(ui_, dark, surface, |ui_| {
            ui_.label(
                egui::RichText::new(t(Key::InterruptedTitle))
                    .strong()
                    .color(p.accent),
            );
            ui_.label(
                egui::RichText::new(t(Key::InterruptedBody))
                    .size(ui::TEXT_SMALL)
                    .color(p.muted),
            );
            ui_.add_space(2.0);
            if w::button(
                ui_,
                dark,
                t(Key::InterruptedRestore),
                w::ButtonStyle::Accent,
                !busy,
            )
            .clicked()
            {
                restore = true;
            }
        });
        if restore {
            self.start_restore();
        }
    }

    /// Puts every core back to what it was proven to hold, in the background.
    pub(super) fn start_restore(&mut self) {
        if !self.is_preview() {
            let (tx, rx) = mpsc::channel();
            self.restore_busy = Some(rx);
            let link = self.link.clone();
            std::thread::spawn(move || {
                let code = match link {
                    Some(l) => i32::from(!l.resume()),
                    None => commands::resume(&[]),
                };
                let _ = tx.send(code);
            });
        }
    }

    pub(super) fn stop_run(&mut self) {
        self.carry = None;
        match &self.link {
            Some(link) => link.stop(),
            None => os::request_cancel(),
        }
        self.command(Command::Stop);
    }

    pub(super) fn refresh_log_tail(&mut self) {
        let dir = self.store.logs_dir();
        let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("pbo_"))
            })
            .collect();
        files.sort();
        self.log_tail = match files.last().and_then(|f| std::fs::read(f).ok()) {
            Some(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let lines: Vec<String> = text.lines().map(str::to_string).collect();
                let skip = lines.len().saturating_sub(400);
                lines.into_iter().skip(skip).collect()
            }
            None => Vec::new(),
        };
    }
    // ── Windows: the BIOS list and Driver & Engines ───────────────────────

    pub(super) fn windows(&mut self, ctx: &egui::Context) {
        let dark = self.dark;
        let lang = self.lang;
        let t = move |k: Key| text::tr(lang, k);

        if self.show_bios {
            let mut open = true;
            let mut copy = false;
            let mut set_again = false;
            let earlier = self.earlier_result().cloned();
            let values = match &earlier {
                Some(k) if self.bios_earlier => k.values.clone(),
                _ => self.held.clone(),
            };
            egui::Window::new(t(Key::BiosTitle))
                .open(&mut open)
                .collapsible(false)
                .vscroll(true)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui_| {
                    ui_.set_width(560.0);
                    ui_.label(egui::RichText::new(t(Key::BiosBody)).size(ui::TEXT_SMALL));
                    ui_.add_space(8.0);
                    // After a restart the cores no longer hold what was proven: both lists are here.
                    if let Some(k) = &earlier {
                        let mut which = usize::from(self.bios_earlier);
                        if w::segmented(
                            ui_,
                            self.dark,
                            &mut which,
                            &[t(Key::BiosNow), t(Key::BiosEarlier)],
                        ) {
                            self.bios_earlier = which == 1;
                        }
                        if self.bios_earlier {
                            ui_.label(
                                egui::RichText::new(text::proven_at(
                                    lang,
                                    &k.at,
                                    k.rounds,
                                    &k.cores,
                                    k.values.len(),
                                ))
                                .size(ui::TEXT_SMALL),
                            );
                        }
                        ui_.add_space(4.0);
                    }
                    // Two columns, so that also sixteen cores need no scrolling.
                    let half = values.len().div_ceil(2);
                    ui_.columns(2, |cols| {
                        for (c, v) in values.iter().enumerate() {
                            let line = if *v < 0 {
                                format!("Core {c:>2}   {v:>4}   ({}, {})", t(Key::BiosNegative), -v)
                            } else {
                                format!("Core {c:>2}   {v:>4}")
                            };
                            cols[c / half.max(1)]
                                .label(egui::RichText::new(line).monospace().size(13.0));
                        }
                    });
                    ui_.add_space(8.0);
                    ui_.horizontal(|ui_| {
                        if w::button(ui_, self.dark, t(Key::Copy), w::ButtonStyle::Accent, true)
                            .clicked()
                        {
                            copy = true;
                        }
                        if earlier.is_some()
                            && self.bios_earlier
                            && w::button(
                                ui_,
                                self.dark,
                                t(Key::SetAgain),
                                w::ButtonStyle::Quiet,
                                Controls::of(&self.state).can_edit_plan,
                            )
                            .clicked()
                        {
                            set_again = true;
                        }
                    });
                });
            if set_again {
                self.set_earlier_result();
            }
            if copy {
                let text = values
                    .iter()
                    .enumerate()
                    .map(|(c, v)| format!("Core {c}: {v}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                ctx.copy_text(text);
                self.say_toast(t(Key::Copied));
            }
            self.show_bios = open;
        }

        if self.show_setup {
            let mut open = true;
            egui::Window::new(t(Key::DriverEngines))
                .open(&mut open)
                .collapsible(false)
                .vscroll(true)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui_| {
                    ui_.set_width(460.0);
                    self.setup_content(ui_, dark);
                });
            self.show_setup = open;
        }
    }

    /// "Ready for a long run?": the checks of the machine, and forgetting what the program has learned.
    fn readiness_content(&mut self, ui_: &mut egui::Ui, dark: bool) {
        let lang = self.lang;
        let t = move |k: Key| text::tr(lang, k);
        let p = ui::palette(dark);
        let idle = Controls::of(&self.state).can_edit_plan;
        let mut check = false;
        let mut forget = false;
        ui::row(ui_, t(Key::ReadyTitle), None, |ui_| {
            if w::button(ui_, dark, t(Key::ReadyCheck), w::ButtonStyle::Quiet, true).clicked() {
                check = true;
            }
        });
        ui::row(ui_, t(Key::LearnedTitle), None, |ui_| {
            if w::button(ui_, dark, t(Key::ForgetMemory), w::ButtonStyle::Quiet, idle).clicked() {
                forget = true;
            }
        });
        if let Some(list) = self.readiness.clone() {
            ui_.add_space(4.0);
            for c in &list {
                let (label, hint) = match c.item {
                    pbo_core::readiness::Item::LogonTask => {
                        (Key::ReadyLogonTask, Key::ReadyLogonTaskHint)
                    }
                    pbo_core::readiness::Item::AutoLogin => {
                        (Key::ReadyAutoLogin, Key::ReadyAutoLoginHint)
                    }
                    pbo_core::readiness::Item::Sleep => (Key::ReadySleep, Key::ReadySleepHint),
                    pbo_core::readiness::Item::Disk => (Key::ReadyDisk, Key::ReadyDiskHint),
                    pbo_core::readiness::Item::Temperature => {
                        (Key::ReadyTemperature, Key::ReadyTemperatureHint)
                    }
                };
                ui_.horizontal(|ui_| {
                    let (kind, mark) = match c.level {
                        pbo_core::readiness::Level::Ok => (ChipKind::Ok, "ok"),
                        pbo_core::readiness::Level::Warn => (ChipKind::Accent, "!"),
                        pbo_core::readiness::Level::Unknown => (ChipKind::Muted, "?"),
                    };
                    ui::chip(ui_, dark, mark, kind);
                    ui_.label(t(label));
                });
                if c.level == pbo_core::readiness::Level::Warn {
                    ui_.add(
                        egui::Label::new(
                            egui::RichText::new(t(hint))
                                .size(ui::TEXT_SMALL)
                                .color(p.muted),
                        )
                        .wrap(),
                    );
                }
            }
        }
        if check {
            let held: BTreeMap<u32, i32> = self
                .held
                .iter()
                .enumerate()
                .map(|(c, v)| (c as u32, *v))
                .collect();
            let (cores, chip) = self
                .info
                .as_ref()
                .map_or((0, -30), |i| (i.cores, i.deepest));
            let hours =
                self.plan
                    .worst_case_seconds(cores, &held, &self.knowledge, chip) as f64
                    / 3600.0;
            self.readiness = Some(pbo_core::readiness::evaluate(&crate::ready::gather(hours)));
        }
        if forget {
            self.forget_learned();
        }
    }

    pub(super) fn forget_learned(&mut self) {
        if self.is_preview() {
            return;
        }
        let _ = std::fs::remove_file(self.store.root.join("core_knowledge.json"));
        self.knowledge.clear();
        self.say_toast(self.t(Key::Forgotten));
    }

    /// Installs a test program or the driver in the background; the result comes through `poll_setup`.
    pub(super) fn start_setup(&mut self, which: &str) {
        if self.is_preview() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.setup_busy = Some(rx);
        self.setup_problem = None;
        let which = which.to_string();
        std::thread::spawn(move || {
            let mut problems = Vec::new();
            let code = if which == "everything" {
                crate::setup::everything(&mut problems)
            } else {
                crate::setup::run_collecting(&[which], &mut problems)
            };
            let _ = tx.send(if code == 0 {
                Ok(())
            } else {
                Err(problems.join("\n"))
            });
        });
    }

    fn setup_content(&mut self, ui_: &mut egui::Ui, dark: bool) {
        let lang = self.lang;
        let t = move |k: Key| text::tr(lang, k);
        let mut page = self.setup_page;
        w::segmented(
            ui_,
            dark,
            &mut page,
            &[t(Key::SetupPageParts), t(Key::SetupPageSettings)],
        );
        self.setup_page = page;
        ui_.add_space(4.0);
        if page == 0 {
            self.setup_parts(ui_, dark);
        } else {
            self.setup_settings(ui_, dark);
        }
    }

    /// What the program needs: the processor it found, the test programs and the driver.
    fn setup_parts(&mut self, ui_: &mut egui::Ui, dark: bool) {
        let lang = self.lang;
        let t = move |k: Key| text::tr(lang, k);
        let mut install: Option<&str> = None;
        let busy = self.setup_busy.is_some();
        // A window without rights has no way to open the driver itself, but one that has a helper (which has the rights and read
        // this very processor through it) has proof that the driver works.
        let driver = if self.link.is_some() && self.info.is_some() {
            Ok(())
        } else {
            pbo_smu::driver_status()
        };
        let rows = [
            ("Prime95", "prime95", crate::setup::prime95_present()),
            ("y-cruncher", "ycruncher", crate::setup::ycruncher_present()),
        ];
        let (brand, family, bios) = match &self.info {
            Some(i) => (
                i.brand.clone(),
                i.family_name.clone(),
                os::bios_version().unwrap_or_default(),
            ),
            None => (String::new(), String::new(), String::new()),
        };
        ui::row(ui_, t(Key::InfoProcessor), None, |ui_| {
            ui_.label(format!("{brand} ({family})"));
        });
        ui::row(ui_, t(Key::InfoBios), None, |ui_| {
            ui_.label(&bios);
            let now = os::local_time();
            if self.platform.bios_is_old(now.year, now.month) {
                ui::chip(ui_, dark, t(Key::BiosOld), ChipKind::Accent);
            }
        });
        if let Some(speed) =
            text::memory(lang, self.platform.memory_now, self.platform.memory_rated)
        {
            ui::row(ui_, t(Key::InfoMemory), None, |ui_| {
                ui_.label(&speed);
                if self.platform.memory_below_rating() {
                    ui::chip(ui_, dark, t(Key::MemoryProfileOff), ChipKind::Accent);
                }
            });
        }
        ui_.separator();
        for (label, key, ok) in rows {
            ui::row(ui_, label, None, |ui_| {
                if ok {
                    ui::chip(ui_, dark, t(Key::SetupPresent), ChipKind::Ok);
                } else {
                    if w::button(
                        ui_,
                        dark,
                        t(Key::SetupInstall),
                        w::ButtonStyle::Accent,
                        !busy,
                    )
                    .clicked()
                    {
                        install = Some(key);
                    }
                    ui::chip(ui_, dark, t(Key::SetupMissing), ChipKind::Accent);
                }
            });
        }
        ui::row(ui_, t(Key::SetupDriver), None, |ui_| match &driver {
            Ok(()) => {
                ui::chip(ui_, dark, t(Key::SetupPresent), ChipKind::Ok);
            }
            Err(pbo_smu::Error::DriverUnavailable(5)) => {
                ui::chip(ui_, dark, t(Key::SetupDriverUnknown), ChipKind::Muted);
            }
            Err(_) => {
                if w::button(
                    ui_,
                    dark,
                    t(Key::SetupInstall),
                    w::ButtonStyle::Accent,
                    !busy,
                )
                .clicked()
                {
                    install = Some("pawnio");
                }
                ui::chip(ui_, dark, t(Key::SetupMissing), ChipKind::Accent);
            }
        });
        if !busy
            && !(self.engine_found && self.ycruncher_found && self.driver_present())
            && w::big_button(
                ui_,
                dark,
                t(Key::SetupEverything),
                w::ButtonStyle::Accent,
                true,
            )
            .clicked()
        {
            install = Some("everything");
        }
        // Why the last step failed stays here: a message that is gone after three seconds cannot be read or copied.
        if let Some(problem) = &self.setup_problem {
            let p = ui::palette(dark);
            ui_.add(
                egui::Label::new(
                    egui::RichText::new(problem)
                        .size(ui::TEXT_SMALL)
                        .color(p.danger),
                )
                .wrap()
                .selectable(true),
            );
        }
        // The logon task starts this file with full rights, so whoever can replace it has them (ADR-0010).
        if self.logon_task && !crate::commands::in_protected_folder() {
            ui_.add(
                egui::Label::new(
                    egui::RichText::new(t(Key::LogonFolderWarning))
                        .size(ui::TEXT_SMALL)
                        .color(ui::palette(dark).accent),
                )
                .wrap(),
            );
        }
        if let Some(which) = install {
            self.start_setup(which);
        }
    }

    /// What is set once: the restore point, the message, and the checks before a long run.
    fn setup_settings(&mut self, ui_: &mut egui::Ui, dark: bool) {
        let lang = self.lang;
        let t = move |k: Key| text::tr(lang, k);
        w::checkbox(ui_, dark, &mut self.restore_point, t(Key::RestorePoint))
            .on_hover_text(t(Key::RestorePointTip));
        ui::row(ui_, t(Key::Webhook), Some(t(Key::WebhookTip)), |ui_| {
            let bad = !self.webhook.trim().is_empty()
                && !crate::around::is_web_address(self.webhook.trim());
            let mut field = egui::TextEdit::singleline(&mut self.webhook)
                .hint_text("https://")
                .desired_width(300.0);
            if bad {
                field = field.text_color(ui::palette(dark).danger);
            }
            ui_.add(field);
        });
        ui_.separator();
        self.readiness_content(ui_, dark);
        ui_.separator();
        let mut run_selftest = false;
        // It writes each core's value back: under a run that would undo the value being tested. Without the processor in this
        // process (a window with a helper) there is nothing to test it with.
        let can_selftest = Controls::of(&self.state).can_edit_plan && self.machine.is_some();
        ui::row(ui_, t(Key::InfoWritePath), None, |ui_| {
            if w::button(
                ui_,
                dark,
                t(Key::InfoRunSelftest),
                w::ButtonStyle::Quiet,
                can_selftest,
            )
            .clicked()
            {
                run_selftest = true;
            }
        });
        if run_selftest && !self.is_preview() {
            if let Some(machine) = &self.machine {
                let result = (0..machine.cores).try_for_each(|c| match machine.selftest(c) {
                    Ok((a, b)) if a == b => Ok(()),
                    Ok((a, b)) => Err(format!("core {c}: wrote {a}, read back {b}")),
                    Err(e) => Err(e),
                });
                self.selftest = Some(result);
            }
        }
        match &self.selftest {
            Some(Ok(())) => {
                ui::chip(ui_, dark, t(Key::InfoSelftestOk), ChipKind::Ok);
            }
            Some(Err(e)) => {
                ui::chip(ui_, dark, t(Key::InfoSelftestFailed), ChipKind::Danger);
                ui_.label(e);
            }
            None => {}
        }
    }
}
