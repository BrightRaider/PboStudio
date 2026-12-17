//! What surrounds a run (ADR-0018): the first start with its one button, the crash from daily use that Windows has named a core
//! for, and the end of Auto with what the person wants to happen then.

use super::*;
use crate::{around, daily};
use pbo_ui::widgets as w;

/// What happens when Auto has proven the values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum AtTheEnd {
    #[default]
    Nothing,
    /// The proof goes on, round after round, until it is stopped or a core fails.
    KeepProving,
    ShutDown,
}

impl AtTheEnd {
    pub(super) const ALL: [AtTheEnd; 3] =
        [AtTheEnd::Nothing, AtTheEnd::KeepProving, AtTheEnd::ShutDown];

    pub(super) fn name(self) -> &'static str {
        match self {
            AtTheEnd::Nothing => "nothing",
            AtTheEnd::KeepProving => "keep_proving",
            AtTheEnd::ShutDown => "shut_down",
        }
    }

    pub(super) fn from_name(name: &str) -> Option<AtTheEnd> {
        AtTheEnd::ALL.into_iter().find(|a| a.name() == name)
    }
}

impl App {
    // ── The first start ───────────────────────────────────────────────────

    /// Whether the driver is there. A window without rights cannot open it, which is something else.
    pub(super) fn driver_present(&self) -> bool {
        if self.shot.is_some() && self.is_preview() {
            return !self.preview_no_driver;
        }
        self.link.is_some()
            || self.machine.is_some()
            || matches!(
                pbo_smu::driver_status(),
                Ok(()) | Err(pbo_smu::Error::DriverUnavailable(5))
            )
    }

    /// The first start: what is missing, and one button that puts all of it in place.
    pub(super) fn first_start_card(&mut self, ui_: &mut egui::Ui) {
        let dark = self.dark;
        let p = ui::palette(dark);
        let lang = self.lang;
        let t = move |k: Key| text::tr(lang, k);
        let busy = self.setup_busy.is_some();
        let driver = self.driver_present();
        let problem = self.setup_problem.clone();
        let height = ui_.available_height();
        let mut go = false;
        let surface = ui::Surface {
            margin: 24.0,
            ..ui::Surface::raised(dark)
        };
        ui::surface(ui_, dark, surface, |ui_| {
            ui_.set_min_height(height - 48.0);
            ui_.vertical_centered(|ui_| {
                ui_.add_space(((height - 48.0 - 400.0) / 2.0).max(4.0));
                ui_.label(egui::RichText::new(t(Key::FirstTitle)).size(24.0).strong());
                ui_.add_space(4.0);
                let column = 500.0_f32.min(ui_.available_width());
                ui_.allocate_ui_with_layout(
                    egui::Vec2::new(column, 10.0),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui_| {
                        ui_.add(
                            egui::Label::new(egui::RichText::new(t(Key::FirstBody)).color(p.muted))
                                .wrap(),
                        );
                        ui_.add_space(14.0);
                        for (name, what, ok) in [
                            ("PawnIO", t(Key::FirstDriver), driver),
                            ("Prime95", t(Key::FirstPrime95), self.engine_found),
                            ("y-cruncher", t(Key::FirstYCruncher), self.ycruncher_found),
                        ] {
                            ui::row(ui_, &format!("{name}  ·  {what}"), None, |ui_| {
                                let (word, kind) = if ok {
                                    (t(Key::SetupPresent), ChipKind::Ok)
                                } else {
                                    (t(Key::SetupMissing), ChipKind::Accent)
                                };
                                ui::chip(ui_, dark, word, kind);
                            });
                        }
                        ui_.add_space(14.0);
                        let label = if busy {
                            t(Key::SetupRunning)
                        } else {
                            t(Key::SetupEverything)
                        };
                        go = w::big_button(ui_, dark, label, w::ButtonStyle::Accent, !busy)
                            .clicked();
                        ui_.add_space(6.0);
                        let (note, color) = match &problem {
                            Some(e) if !busy => (e.as_str(), p.danger),
                            _ if busy && !driver => (t(Key::FirstInstaller), p.accent),
                            _ => (t(Key::FirstSource), p.muted),
                        };
                        ui_.add(
                            egui::Label::new(
                                egui::RichText::new(note).size(ui::TEXT_SMALL).color(color),
                            )
                            .wrap()
                            .selectable(true),
                        );
                    },
                );
            });
        });
        if go {
            self.start_setup("everything");
        }
    }

    /// Opens the processor when it has become possible: the driver was installed while the window was open. No restart needed.
    pub(super) fn open_processor_if_possible(&mut self) {
        if self.shot.is_some()
            || self.machine.is_some()
            || self.link.is_some()
            || self.last_try.elapsed() < Duration::from_secs(3)
            || !crate::machine::is_elevated()
        {
            return;
        }
        self.last_try = Instant::now();
        if !self.driver_present() {
            return;
        }
        match Machine::open() {
            Ok(m) => {
                self.info = Some(machine_info(&m));
                self.machine = Some(m);
                self.machine_error = None;
                self.refresh();
            }
            Err(e) => self.machine_error = Some(e),
        }
    }

    // ── A crash in daily use ──────────────────────────────────────────────

    /// Asks the event log, in the background, whether the computer has crashed since this was last looked at.
    pub(super) fn look_for_a_crash(&mut self) {
        if self.held.is_empty() || self.elsewhere {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.crash_search = Some(rx);
        let (store, held) = (self.store.clone(), self.held.clone());
        std::thread::spawn(move || {
            let _ = tx.send(daily::crash(&store, &held));
        });
    }

    pub(super) fn poll_crash(&mut self) {
        if let Some(found) = self.crash_search.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.crash_search = None;
            // A run that was cut off is the business of the other strip.
            if !self.interrupted {
                self.crash = found;
            }
        }
    }

    /// The person has said what is to become of the crash: remembered against its cores, or not.
    pub(super) fn settle_crash(&mut self, remember: bool) {
        let Some(crash) = self.crash.take() else {
            return;
        };
        if self.is_preview() {
            return;
        }
        if remember {
            let (mut knowledge, bios) = self.store.load_knowledge();
            for (core, value) in &crash.cores {
                pbo_core::knowledge::record_failure(&mut knowledge, *core as u32, *value);
            }
            let _ = self.store.save_knowledge(&knowledge, &bios);
            self.knowledge = knowledge;
            self.say_toast(self.t(Key::CrashRemembered));
        }
        daily::dealt_with(&self.store, &crash.time);
    }

    pub(super) fn crash_strip(&mut self, ui_: &mut egui::Ui) {
        let Some(crash) = self.crash.clone() else {
            return;
        };
        let dark = self.dark;
        let p = ui::palette(dark);
        let lang = self.lang;
        let t = move |k: Key| text::tr(lang, k);
        let mut answer = None;
        let surface = ui::Surface {
            margin: 12.0,
            ..ui::Surface::inset(dark).tinted(p.danger, 0.14)
        };
        ui::surface(ui_, dark, surface, |ui_| {
            ui_.label(
                egui::RichText::new(t(Key::CrashTitle))
                    .strong()
                    .color(p.danger),
            );
            ui_.add(
                egui::Label::new(
                    egui::RichText::new(text::crash(
                        lang,
                        &local_time_of(&crash.time),
                        &crash.cores,
                        crash.values_known,
                    ))
                    .size(ui::TEXT_SMALL)
                    .color(p.muted),
                )
                .wrap(),
            );
            ui_.add_space(2.0);
            ui_.horizontal(|ui_| {
                if w::button(
                    ui_,
                    dark,
                    t(Key::CrashRemember),
                    w::ButtonStyle::Accent,
                    true,
                )
                .clicked()
                {
                    answer = Some(true);
                }
                if w::button(ui_, dark, t(Key::CrashIgnore), w::ButtonStyle::Quiet, true).clicked()
                {
                    answer = Some(false);
                }
            });
        });
        if let Some(remember) = answer {
            self.settle_crash(remember);
        }
    }

    /// Keeps what the cores hold, when nothing is being tested, so that a later crash can be judged by it.
    pub(super) fn keep_values(&mut self) {
        // While another program tests, these are its test values.
        if self.worker.is_some()
            || self.elsewhere
            || self.held.is_empty()
            || self.held == self.values_kept
        {
            return;
        }
        self.values_kept = self.held.clone();
        if !self.is_preview() && self.shot.is_none() {
            daily::keep_values(&self.store, &self.held);
        }
    }

    // ── The end of Auto ───────────────────────────────────────────────────

    fn result_now(&self) -> around::Result {
        around::Result {
            cpu: self
                .info
                .as_ref()
                .map_or(String::new(), |i| i.brand.clone()),
            values: self.held.clone(),
            cores: self.plan.cores_or_all(self.held.len()),
            rounds: self.rounds,
            at: around::now_text(),
        }
    }

    /// A round of the proof has passed: what is proven by now is kept, whatever happens next.
    pub(super) fn keep_proven(&mut self) {
        if self.is_preview() || self.held.is_empty() {
            return;
        }
        let result = self.result_now();
        around::proven(&self.store, &result);
        self.kept = Some(result);
    }

    /// Auto is over: the person is told where they want to be told, and the computer goes off if it is to.
    pub(super) fn auto_is_over(&mut self, proven: bool) {
        if self.is_preview() {
            return;
        }
        around::message(
            Some(&self.webhook),
            &around::end_message(&self.result_now(), proven),
        );
        if self.at_the_end == AtTheEnd::ShutDown {
            self.going_off = around::shut_down();
        }
    }

    /// The proof goes on from the result page.
    pub(super) fn go_on_proving(&mut self) {
        self.next_step_of(campaign::Auto::go_on_proving(self.rounds));
    }

    /// What Auto starts with, as the person chose its end.
    pub(super) fn new_auto(&self) -> campaign::Auto {
        match self.at_the_end {
            AtTheEnd::KeepProving => campaign::Auto::keep_proving(),
            _ => campaign::Auto::default(),
        }
    }

    /// While the computer is about to go off: that it does, and the way to stop it.
    pub(super) fn going_off_strip(&mut self, ui_: &mut egui::Ui) {
        if !self.going_off {
            return;
        }
        let dark = self.dark;
        let p = ui::palette(dark);
        let lang = self.lang;
        let mut stop = false;
        let surface = ui::Surface {
            margin: 12.0,
            ..ui::Surface::inset(dark).tinted(p.accent, 0.16)
        };
        ui::surface(ui_, dark, surface, |ui_| {
            ui_.label(
                egui::RichText::new(text::tr(lang, Key::GoingOff))
                    .strong()
                    .color(p.accent),
            );
            stop = w::button(
                ui_,
                dark,
                text::tr(lang, Key::GoingOffStop),
                w::ButtonStyle::Accent,
                true,
            )
            .clicked();
        });
        if stop {
            self.going_off = false;
            if !self.is_preview() {
                around::call_shutdown_back();
            }
        }
    }

    /// The result as a page, written beside the logs and shown in its folder.
    pub(super) fn save_page(&mut self) {
        if self.is_preview() {
            return;
        }
        let path = self.store.root.join("result.html");
        let page = around::page(
            &self.result_now(),
            &self.knowledge,
            env!("CARGO_PKG_VERSION"),
        );
        let saved = crate::store::atomic_write(&path, page.as_bytes()).is_ok();
        if saved {
            os::show_in_folder(&path);
        }
        self.say_toast(self.t(if saved {
            Key::PageSaved
        } else {
            Key::PageNotSaved
        }));
    }

    /// The last proven result, when the cores hold something else now: after a restart the values are gone.
    pub(super) fn earlier_result(&self) -> Option<&around::Result> {
        self.kept
            .as_ref()
            .filter(|k| k.rounds > 0 && k.values.len() == self.held.len() && k.values != self.held)
    }

    /// Puts the last proven result back onto the cores.
    pub(super) fn set_earlier_result(&mut self) {
        let Some(values) = self.earlier_result().map(|k| k.values.clone()) else {
            return;
        };
        self.edit = values
            .iter()
            .enumerate()
            .filter(|(core, v)| self.held.get(*core) != Some(v))
            .map(|(core, v)| (core, *v))
            .collect();
        self.apply_pending();
    }
}

/// An event's time as the person's clock showed it.
fn local_time_of(utc: &str) -> String {
    pbo_core::whea::epoch_seconds(utc)
        .and_then(os::local_from_epoch)
        .map_or(utc.to_string(), |t| {
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}",
                t.year, t.month, t.day, t.hour, t.minute
            )
        })
}

/// What the window shows about this processor.
pub(super) fn machine_info(m: &Machine) -> MachineInfo {
    MachineInfo {
        brand: m.brand.clone(),
        family_name: m.family.name.to_string(),
        verified: m.family.verified,
        cores: m.cores,
        deepest: m.allowed_range().0,
        shallowest: m.allowed_range().1,
        suggested_start: pbo_core::families::suggested_start(&m.family, m.x3d),
        best: ranked(m, pbo_core::quality::Rank::GoldStar),
        second: ranked(m, pbo_core::quality::Rank::SilverStar),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window without hardware that behaves like the real one, at rest, with a folder of its own.
    fn window(tag: &str) -> App {
        let mut app = App::for_preview(&egui::Context::default(), "ready", true, false);
        app.shot = None;
        app.store = Store {
            root: std::env::temp_dir().join(format!("pbo-extras-{tag}-{}", std::process::id())),
        };
        app
    }

    #[test]
    fn a_crash_is_remembered_only_when_the_person_says_so_and_is_not_news_again() {
        for remember in [true, false] {
            let mut app = window(if remember { "yes" } else { "no" });
            app.crash = Some(daily::Crash {
                time: "2026-12-04T14:14:30.0Z".into(),
                cores: vec![(0, -20), (4, -28)],
                values_known: true,
            });
            app.settle_crash(remember);
            let (known, _) = app.store.load_knowledge();
            let failed = |c: u32| known.get(&c).and_then(|k| k.worst_failed);
            let expected = if remember {
                (Some(-20), Some(-28))
            } else {
                (None, None)
            };
            assert_eq!((failed(0), failed(4)), expected);
            assert!(app.crash.is_none());
            assert!(app.store.root.join("whea_seen.json").is_file());
            let _ = std::fs::remove_dir_all(&app.store.root);
        }
    }

    #[test]
    fn a_proven_result_is_kept_and_offered_again_once_the_values_are_gone() {
        let mut app = window("kept");
        app.rounds = 2;
        app.keep_proven();
        assert!(app.earlier_result().is_none(), "the cores still hold it");
        let proven = app.held.clone();
        app.held = vec![0; proven.len()];
        assert_eq!(app.earlier_result().unwrap().values, proven);
        let cpu = app.info.as_ref().unwrap().brand.clone();
        let read = around::kept(&app.store, &cpu, proven.len(), -30).unwrap();
        assert_eq!((read.values, read.rounds), (proven, 2));
        let _ = std::fs::remove_dir_all(&app.store.root);
    }

    #[test]
    fn the_values_of_every_start_follow_the_proof_only_where_they_are_set_at_every_start() {
        let mut app = window("logon");
        app.rounds = 1;
        app.keep_proven();
        assert!(app.store.load_saved_profile().is_none());
        app.store.save_profile("old", &[-1], "then").unwrap();
        app.keep_proven();
        let (_, values) = app.store.load_saved_profile().unwrap();
        assert_eq!(values.len(), app.held.len());
        let _ = std::fs::remove_dir_all(&app.store.root);
    }

    #[test]
    fn the_end_of_auto_has_a_name_that_is_read_back() {
        for a in AtTheEnd::ALL {
            assert_eq!(AtTheEnd::from_name(a.name()), Some(a));
        }
        assert_eq!(AtTheEnd::from_name("sleep"), None);
    }
}
