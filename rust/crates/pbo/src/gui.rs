//! The window (ADR-0009). It decides nothing: it reads the plan and the run state, draws them, and turns what the
//! person does into commands. The run itself is `commands::run_with` and `commands::tune_with` on a worker thread,
//! the same code the command line runs; they report back through a channel.

use std::collections::{BTreeMap, VecDeque};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui;
use pbo_app::plan::{Engine, Plan, Search};
use pbo_app::text::{self, Key, Lang};
use pbo_core::auto::Intensity;
use pbo_core::campaign;
use pbo_core::knowledge::Knowledge;
use pbo_core::runstate::{self, Command, Controls, HaltReason, State};
use pbo_os as os;
use pbo_ui::{self as ui, ChipKind};

use crate::commands::{self, Options};
use crate::helperlink::{Link, Remote, WINDOW_PIPE};
use crate::machine::{Machine, Sample};
use crate::session::Event;
use crate::store::Store;
use crate::stress;

mod agent;
mod bar;
mod cores;
mod extras;
mod header;
mod layout;
mod pages;
mod panel;
mod preview;
pub use agent::AGENT_PIPE;
#[cfg(test)]
pub use agent::SWITCH_OFF;
use extras::{machine_info, AtTheEnd};
pub use preview::preview;
use preview::Shot;

const HISTORY: usize = 240;
const IDLE_REFRESH: Duration = Duration::from_secs(2);

struct Worker {
    rx: Receiver<Event>,
}

/// What the window shows about the processor. Separate from the hardware handle so that a state can be drawn without
/// any hardware (the previews).
#[derive(Clone)]
struct MachineInfo {
    brand: String,
    family_name: String,
    verified: bool,
    cores: usize,
    deepest: i32,
    shallowest: i32,
    /// Where the search begins for a core that holds nothing yet (the family's suggestion).
    suggested_start: i32,
    /// The best and the second best core, as the processor (or Windows, from its values) ranks them; none without a ranking.
    best: Option<usize>,
    second: Option<usize>,
}

struct App {
    dark: bool,
    lang: Lang,
    tab: usize,
    plan: Plan,
    /// No core is chosen. The plan says "no cores" by an empty list, which means all of them, so the case where the person
    /// has switched every core off is kept here, and nothing can be started while it holds.
    none_selected: bool,
    /// Step, safety and start of Auto are shown (opened with a button, session only).
    auto_more: bool,
    /// After a crash: how Auto was started, to be carried on as soon as the window is ready.
    pending_continue: Option<Vec<String>>,
    /// When the countdown before that ends; the person can stop it until then.
    continue_deadline: Option<Instant>,
    /// The Auto that is going on: where the campaign stands, so the window takes each next step.
    carry: Option<campaign::Auto>,
    /// How thorough Auto is: remembered with the plan.
    intensity: Intensity,
    /// The steps of the search Auto makes, when the person chose their own; none: those of the intensity.
    auto_step: Option<u32>,
    /// The campaign phase the next run is part of (0: none), set by Auto, taken by the start.
    next_phase: u32,
    /// The campaign phase of the run that is going on (0: none): what the run view calls its step.
    run_phase: u32,
    /// Which page of the plan builder is open: 0 what to test, 1 how to run.
    adv_page: usize,
    /// A run ended and the window should call for attention in the taskbar: true when it ended badly.
    attention: Option<bool>,
    machine: Option<Machine>,
    /// The helper with the rights, when this window runs without them (mode B).
    link: Option<Link>,
    /// This window started the helper, so it ends it again when nothing is running.
    started_helper: bool,
    /// Asked for the helper and waiting for it to answer.
    waiting_for_helper: Option<Instant>,
    quit: std::sync::Arc<std::sync::atomic::AtomicBool>,
    info: Option<MachineInfo>,
    machine_error: Option<String>,
    engine_found: bool,
    ycruncher_found: bool,
    /// How the last Auto ended, for the result page; none while one runs, or when the last run was not Auto.
    auto_end: Option<AutoEnd>,
    /// The door an agent comes to; none without rights, or when another window has it.
    agent: Option<agent::Service>,
    /// The switch: whether the agent may change things. Only a click in this window turns it.
    agent_allowed: bool,
    /// When the agent last changed something.
    agent_acted: Option<Instant>,
    /// The cores that were tested at the temperature limit in the run that is on the screen, and the clock each lost (MHz).
    throttled: BTreeMap<usize, Option<u32>>,
    /// The run on the screen was started by the agent.
    run_by_agent: bool,
    /// The theme was changed from outside the drawing and has to be applied.
    theme_changed: bool,
    /// What happens when Auto has proven the values: remembered.
    at_the_end: AtTheEnd,
    /// The rounds of the proof the values on the cores have passed.
    rounds: u32,
    /// The last result that was proven, from this run or an earlier one.
    kept: Option<crate::around::Result>,
    /// The computer is about to go off, and it can still be stopped.
    going_off: bool,
    /// The person's own address for a message at the end; empty for none.
    webhook: String,
    /// A restore point of Windows before values are changed.
    restore_point: bool,
    /// A crash from daily use the person has not dealt with yet, and the search for one.
    crash: Option<crate::daily::Crash>,
    crash_search: Option<Receiver<Option<crate::daily::Crash>>>,
    /// What was last kept of the values, for judging a later crash.
    values_kept: Vec<i32>,
    /// The memory and the BIOS, as the firmware describes them.
    platform: crate::platform::Platform,
    /// When the processor was last tried, while the window has none.
    last_try: Instant,
    /// A preview of the first start: the driver is not there.
    preview_no_driver: bool,
    /// The list for the BIOS shows the last proven result instead of what the cores hold.
    bios_earlier: bool,
    /// What every core held when the run (for Auto: its first step) began; none when no run or result is on the screen.
    run_from: Option<Vec<i32>>,
    held: Vec<i32>,
    knowledge: Knowledge,
    state: State,
    worker: Option<Worker>,
    log: Vec<String>,
    temp: VecDeque<f32>,
    ppt: VecDeque<f32>,
    vcore: VecDeque<f32>,
    last_sample: Sample,
    last_refresh: Instant,
    began: bool,
    test_began: Instant,
    test_seconds: u64,
    current: Option<(usize, i32)>,
    /// The longest the run can still take (for Auto: all its steps), in seconds, and when that was worked out.
    run_left: Option<(Instant, f64)>,
    /// How many tests the run has (0: not known, as in a search), and how many have begun.
    run_tests: u32,
    run_tests_begun: u32,
    /// Another PboStudio is at work on the processor: what the cores hold now is its test values.
    elsewhere: bool,
    /// How many cores the run that is going on tests, and those it has begun so far: "core 2 of 3".
    run_cores: usize,
    run_seen: Vec<usize>,
    toast: Option<(String, Instant)>,
    selftest: Option<Result<(), String>>,
    readiness: Option<Vec<pbo_core::readiness::Check>>,
    /// A setup step that is running: the channel its result comes back on, with the reason when it failed.
    setup_busy: Option<Receiver<Result<(), String>>>,
    /// Why the last setup step failed; shown in Drivers & Engines until the next one is started.
    setup_problem: Option<String>,
    /// Putting the proven values back after a cut-off run.
    restore_busy: Option<Receiver<i32>>,
    /// The last run did not end (a state file is there).
    interrupted: bool,
    /// Values typed into the core rows, not yet written.
    edit: std::collections::BTreeMap<usize, i32>,
    /// Whether the logon task is installed; asked at start and after a change, not every frame.
    logon_task: bool,
    /// Values are kept that the logon task sets.
    logon_profile: bool,
    /// The logon task carries Auto on after a crash.
    logon_continue: bool,
    store: Store,
    shot: Option<Shot>,
    /// What was last written to `window.json`, to write again only when something changed.
    window_saved: String,
    first_frame: bool,
    /// The drawer at the bottom: 0 the telemetry, 1 the log.
    drawer: Option<u8>,
    show_bios: bool,
    show_setup: bool,
    /// Which page of that window is open: 0 the programs, 1 the settings.
    setup_page: usize,
    profile_pick: usize,
    /// What the cores held when the window opened: after a restart these are the BIOS values.
    start_values: Vec<i32>,
    log_tail: Vec<String>,
}

fn push(history: &mut VecDeque<f32>, value: Option<f32>) {
    if let Some(v) = value {
        if history.len() == HISTORY {
            history.pop_front();
        }
        history.push_back(v);
    }
}

impl App {
    pub(crate) fn new(cc: &eframe::CreationContext) -> App {
        let dark = true;
        ui::apply(&cc.egui_ctx, dark);
        let elevated = crate::machine::is_elevated();
        let (machine, machine_error) = if elevated {
            match Machine::open() {
                Ok(m) => (Some(m), None),
                Err(e) => (None, Some(e)),
            }
        } else {
            (None, None)
        };
        let info = machine.as_ref().map(machine_info);
        // Without rights, a helper that is already running (started earlier, or by a run that outlived its window) is
        // picked up; nothing is started without the person asking.
        let link = if elevated {
            None
        } else {
            let l = Link::new(WINDOW_PIPE);
            l.status().ok().map(|_| l)
        };
        let store = Store::beside_program();
        let (knowledge, _) = store.load_knowledge();
        let mut app = App {
            dark,
            lang: if os::ui_language_is_german() {
                Lang::De
            } else {
                Lang::En
            },
            tab: 0,
            plan: Plan::recommended(),
            none_selected: false,
            auto_more: false,
            pending_continue: None,
            continue_deadline: None,
            carry: None,
            // Chosen beforehand: the quick run is the efficient one (the proof at the end is the same length in every run of
            // it, and short tests of 2 to 3 minutes are what find a core that does not hold).
            intensity: Intensity::Fast,
            auto_step: None,
            next_phase: 0,
            run_phase: 0,
            adv_page: 0,
            attention: None,
            machine,
            link,
            started_helper: false,
            waiting_for_helper: None,
            quit: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            info,
            machine_error,
            engine_found: stress::find_prime95().is_some(),
            ycruncher_found: crate::setup::ycruncher_present(),
            auto_end: None,
            agent: if elevated {
                agent::open(&cc.egui_ctx)
            } else {
                None
            },
            agent_allowed: false,
            agent_acted: None,
            throttled: BTreeMap::new(),
            run_by_agent: false,
            theme_changed: false,
            at_the_end: AtTheEnd::Nothing,
            rounds: 0,
            kept: None,
            going_off: false,
            webhook: String::new(),
            restore_point: true,
            crash: None,
            crash_search: None,
            values_kept: Vec::new(),
            platform: crate::platform::read(),
            last_try: Instant::now(),
            preview_no_driver: false,
            bios_earlier: false,
            run_from: None,
            held: Vec::new(),
            knowledge,
            state: State::Ready,
            worker: None,
            log: Vec::new(),
            temp: VecDeque::new(),
            ppt: VecDeque::new(),
            vcore: VecDeque::new(),
            last_sample: Sample::default(),
            last_refresh: Instant::now() - IDLE_REFRESH,
            began: false,
            test_began: Instant::now(),
            test_seconds: 0,
            current: None,
            run_left: None,
            run_tests: 0,
            run_tests_begun: 0,
            elsewhere: false,
            run_cores: 0,
            run_seen: Vec::new(),
            toast: None,
            selftest: None,
            readiness: None,
            setup_busy: None,
            setup_problem: None,
            restore_busy: None,
            interrupted: false,
            edit: std::collections::BTreeMap::new(),
            logon_task: false,
            logon_profile: false,
            logon_continue: false,
            store,
            shot: None,
            window_saved: String::new(),
            first_frame: true,
            drawer: None,
            show_bios: false,
            show_setup: false,
            setup_page: 0,
            profile_pick: 0,
            start_values: Vec::new(),
            log_tail: Vec::new(),
        };
        // What the window remembered: the theme, the language and the plan. Saved on every change, not at the end, because
        // a crash is the normal case here.
        let saved = app.store.load_window();
        if let Some(d) = saved.dark {
            app.dark = d;
            ui::apply(&cc.egui_ctx, d);
        }
        match saved.language.as_deref() {
            Some("de") => app.lang = Lang::De,
            Some("en") => app.lang = Lang::En,
            _ => {}
        }
        if let Some(p) = saved.plan.and_then(|t| Plan::from_toml(&t).ok()) {
            app.plan = p;
        }
        if let Some(i) = saved.intensity.as_deref().and_then(Intensity::from_id) {
            app.intensity = i;
        }
        app.auto_step = saved
            .auto_step
            .filter(|n| (1..=pbo_core::tuner::MAX_STEP as u32).contains(n));
        app.at_the_end = match (saved.keep_proving, saved.shut_down_after) {
            (Some(true), _) => AtTheEnd::KeepProving,
            (_, Some(true)) => AtTheEnd::ShutDown,
            _ => AtTheEnd::Nothing,
        };
        app.restore_point = saved.restore_point != Some(false);
        app.webhook = saved.webhook.unwrap_or_default();
        app.window_saved = app.window_state();
        app.interrupted = app.store.read_run_state().is_some();
        app.logon_profile = app.store.load_saved_profile().is_some();
        app.logon_task = crate::ready::logon_task_installed();
        app.logon_continue = crate::ready::logon_task_continues();
        let bios = os::bios_version().unwrap_or_default();
        if let Some((old, new)) = app.store.set_aside_if_changed(&bios, &os::brand_string()) {
            let text = text::tr(app.lang, Key::BiosChangedSetAside)
                .replace("{old}", &old)
                .replace("{new}", &new);
            app.say_toast(&text);
        }
        app.refresh();
        app.kept = app
            .info
            .as_ref()
            .and_then(|i| crate::around::kept(&app.store, &i.brand, i.cores, i.deepest));
        app.look_for_a_crash();
        if CONTINUE_RUN.load(std::sync::atomic::Ordering::SeqCst) {
            let notice = CONTINUE_NOTICE.lock().ok().and_then(|mut n| n.take());
            if let Some(message) = notice {
                // Auto is not carried on (too many crashes in a row): the window opens and says so.
                app.say_toast(&message);
            } else {
                app.pending_continue =
                    std::fs::read_to_string(app.store.root.join("auto_last.txt"))
                        .ok()
                        .map(|t| {
                            t.lines()
                                .filter(|l| !l.is_empty())
                                .map(str::to_string)
                                .collect()
                        });
                let seconds = CONTINUE_COUNTDOWN.load(std::sync::atomic::Ordering::SeqCst);
                app.continue_deadline = Some(Instant::now() + Duration::from_secs(seconds));
            }
        }
        app
    }

    fn t(&self, key: Key) -> &'static str {
        text::tr(self.lang, key)
    }

    /// Reads the held values and one sample from the processor (only when no run is using it).
    /// Takes in what the helper says about the processor.
    fn apply_remote(&mut self, r: &Remote) {
        self.info = Some(MachineInfo {
            brand: r.cpu.clone(),
            family_name: r.family.clone(),
            verified: r.verified,
            cores: r.cores,
            deepest: r.deepest,
            shallowest: r.shallowest,
            suggested_start: r.suggested_start,
            best: r.best,
            second: r.second,
        });
        self.held = r.margins.clone();
    }

    fn refresh(&mut self) {
        self.last_refresh = Instant::now();
        // A run of this window's own has its worker; whoever else holds the lock is another program.
        self.elsewhere = self.worker.is_none() && !self.is_preview() && os::RunLock::is_taken();
        if let Some(link) = self.link.clone() {
            match link.status() {
                Ok(r) => self.apply_remote(&r),
                Err(_) => {
                    // The helper is gone: back to asking for one.
                    self.link = None;
                    self.info = None;
                    return;
                }
            }
            if let Ok(s) = link.sample() {
                push(&mut self.temp, s.temperature);
                push(&mut self.ppt, s.ppt_watts);
                push(&mut self.vcore, s.core_volts.map(|v| v as f32));
                self.last_sample = s;
            }
        } else if let Some(m) = &self.machine {
            self.held = crate::parking::shown(m.read_margins().unwrap_or_default());
            let s = m.sample();
            push(&mut self.temp, s.temperature);
            push(&mut self.ppt, s.ppt_watts);
            push(&mut self.vcore, s.core_volts.map(|v| v as f32));
            self.last_sample = s;
        }
        if self.start_values.is_empty() && !self.held.is_empty() && !self.elsewhere {
            self.start_values = self.held.clone();
        }
        if self.drawer == Some(1) {
            self.refresh_log_tail();
        }
        self.knowledge = self.store.load_knowledge().0;
        self.keep_values();
    }

    /// What the cores hold and what is known about them, read again in the middle of a run: the rows show the value under
    /// test, and a core that is done shows what it was locked at.
    fn refresh_values(&mut self) {
        if let Some(link) = &self.link {
            if let Ok(r) = link.status() {
                self.held = r.margins;
            }
        } else if let Some(held) = self.machine.as_ref().and_then(|m| m.read_margins().ok()) {
            self.held = crate::parking::shown(held);
        }
        self.knowledge = self.store.load_knowledge().0;
    }

    /// The result has been seen: back to the start.
    fn dismiss_result(&mut self) {
        self.command(Command::Dismiss);
        self.run_from = None;
        self.run_by_agent = false;
        self.throttled.clear();
        self.auto_end = None;
        self.rounds = 0;
    }

    fn command(&mut self, c: Command) {
        match runstate::apply(&self.state, c) {
            Ok(next) => {
                self.state = next;
                // A run that is over (however it ended) is nothing to carry on after a crash.
                if matches!(
                    self.state,
                    State::Ready | State::Finished | State::Halted(_)
                ) && !self.is_preview()
                {
                    let _ = std::fs::remove_file(self.store.root.join("auto_last.txt"));
                    let _ = std::fs::remove_file(self.store.root.join("auto_resume.txt"));
                }
            }
            Err(e) => self
                .log
                .push(format!("(ignored: {:?} in {:?})", e.command, e.from)),
        }
    }

    fn start(&mut self) {
        let plan = self.plan.clone();
        self.start_with(plan);
    }

    /// Whether this window is a preview with made-up numbers: what a scripted click does must stay inside the picture. Nothing
    /// that writes a file, a task or a value, installs something or starts a run may happen then (the scripted real runs
    /// are the one exception and say so themselves).
    pub(super) fn is_preview(&self) -> bool {
        self.shot.as_ref().is_some_and(|s| !s.is_live_run())
    }

    /// Starts a run of this plan, the same way whichever page asked for it.
    fn start_with(&mut self, plan: Plan) {
        // Nothing is chosen: a plan with no cores would mean all of them, which is not what the person asked for.
        if !self.has_cores() {
            return;
        }
        // A preview has made-up numbers and no hardware: a scripted click on a start button must not start a real run.
        if self.shot.as_ref().is_some_and(|s| !s.is_live_run()) {
            return;
        }
        // Asked anew: it may have begun since the last look.
        if !self.is_preview() && os::RunLock::is_taken() {
            self.elsewhere = true;
            self.next_phase = 0;
            self.say_toast(self.t(Key::ElsewhereTitle));
            return;
        }
        self.run_phase = std::mem::take(&mut self.next_phase);
        self.auto_end = None;
        // A run that is no step of Auto says nothing about the proof.
        if self.run_phase == 0 {
            self.rounds = 0;
        }
        let o = Options::from_plan(&plan);
        let tune = plan.search != Search::Off;
        self.run_cores = if plan.cores.is_empty() {
            self.info.as_ref().map_or(0, |i| i.cores)
        } else {
            plan.cores.len()
        };
        self.run_seen.clear();
        self.run_tests_begun = 0;
        self.run_tests = self.tests_of(&plan);
        // The rest of Auto where this is a step of it; otherwise the plan alone.
        let left = match self.campaign_view() {
            Some(view) if self.run_phase > 0 => view.estimate.total_minutes * 60.0,
            _ => self.longest_seconds(&plan),
        };
        self.run_left = Some((Instant::now(), left));
        // The run is shown on the first page, wherever it was started.
        self.tab = 0;
        // Auto takes its steps one after the other: the first of them is where it began.
        if self.run_from.is_none() {
            self.run_from = Some(self.held.clone());
        }
        self.command(Command::Start);
        if self.state != State::Preparing {
            return;
        }
        os::reset_cancel();
        self.log.clear();
        self.began = false;
        self.current = None;
        let (tx, rx) = mpsc::channel();
        if let Some(link) = self.link.clone() {
            // Mode B: the helper runs it; this window watches. The helper keeps going if the window closes.
            if let Err(e) = link.start(&plan) {
                self.log.push(e);
                self.command(Command::Abort(HaltReason::Inconclusive));
                return;
            }
            self.quit.store(false, std::sync::atomic::Ordering::SeqCst);
            link.bridge(tx, self.quit.clone());
            self.worker = Some(Worker { rx });
            return;
        }
        self.worker = Some(Worker { rx });
        // The worker opens its own handles to the driver; the window keeps its own for reading.
        std::thread::spawn(move || commands::work(&o, tune, tx));
    }

    fn poll_worker(&mut self) {
        let mut events = Vec::new();
        if let Some(w) = &self.worker {
            loop {
                match w.rx.try_recv() {
                    Ok(e) => events.push(e),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        // Whoever did the run is gone without a word: it is over, and not well.
                        if !events.iter().any(|e| matches!(e, Event::Finished(_))) {
                            events.push(Event::Finished(1));
                        }
                        break;
                    }
                }
            }
        }
        for e in events {
            match e {
                Event::Line(l) => {
                    if let Some((core, lost)) = pbo_core::throttle::read_line(&l) {
                        self.throttled.insert(core, lost);
                    }
                    self.log.push(l)
                }
                Event::Sample(sample) => {
                    push(&mut self.temp, sample.temperature);
                    push(&mut self.ppt, sample.ppt_watts);
                    push(&mut self.vcore, sample.core_volts.map(|v| v as f32));
                    self.last_sample = sample;
                }
                Event::Progress {
                    core,
                    margin,
                    seconds,
                } => {
                    self.current = Some((core, margin));
                    self.refresh_values();
                    if !self.run_seen.contains(&core) {
                        self.run_seen.push(core);
                    }
                    self.test_began = Instant::now();
                    self.test_seconds = seconds;
                    self.run_tests_begun += 1;
                    if self.began {
                        self.command(Command::Advance {
                            phase: self.run_phase,
                            core: core as u32,
                        });
                    } else {
                        self.began = true;
                        self.command(Command::Begin {
                            phase: self.run_phase,
                            core: core as u32,
                        });
                    }
                }
                Event::Finished(code) => {
                    self.worker = None;
                    self.attention = Some(code != 0);
                    match &self.state {
                        State::Stopping => self.command(Command::Done),
                        // Stopped from outside the window (Ctrl+C in the console it was started from): stopped is stopped, and
                        // Auto does not take its next step.
                        State::Running { .. } if self.link.is_none() && os::cancelled() => {
                            self.carry = None;
                            self.command(Command::Stop);
                            self.command(Command::Done)
                        }
                        State::Running { .. } => self.command(Command::Done),
                        State::Preparing => self.command(Command::Abort(HaltReason::Inconclusive)),
                        _ => {}
                    }
                    self.current = None;
                    self.interrupted = self.store.read_run_state().is_some();
                    self.refresh();
                }
            }
        }
    }

    /// While waiting for a helper that was just asked for: look for it, and when it answers, take it over, together
    /// with a run it may already be doing.
    fn meet_helper(&mut self) {
        let Some(since) = self.waiting_for_helper else {
            return;
        };
        if self.link.is_some() || since.elapsed() > Duration::from_secs(60) {
            self.waiting_for_helper = None;
            return;
        }
        if self.last_refresh.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_refresh = Instant::now();
        let link = Link::new(WINDOW_PIPE);
        if let Ok(remote) = link.status() {
            self.waiting_for_helper = None;
            self.apply_remote(&remote);
            if remote.running {
                self.picked_up_run(&link);
            }
            self.link = Some(link);
        }
    }

    /// A run the helper is already doing (it outlived an earlier window): watch it.
    fn picked_up_run(&mut self, link: &Link) {
        self.command(Command::Start);
        if self.state != State::Preparing {
            return;
        }
        // Whose run it is, and so which phase of the campaign and how long it takes, is not known.
        self.run_phase = 0;
        self.run_left = None;
        self.run_tests = 0;
        self.began = false;
        let (tx, rx) = mpsc::channel();
        self.quit.store(false, std::sync::atomic::Ordering::SeqCst);
        link.bridge(tx, self.quit.clone());
        self.worker = Some(Worker { rx });
    }

    /// After a crash: counts down in the window, where it can be stopped (the button, or `pbo resume --cancel`), and then,
    /// once the window is ready (it reads the processor, nothing else is going on), sets Auto up the way it was started and
    /// starts it, as if the person had pressed *Continue*.
    fn continue_if_pending(&mut self) {
        if self.pending_continue.is_none() {
            return;
        }
        if crate::autorun::cancel_requested(&self.store) {
            self.cancel_continuation();
            return;
        }
        if self
            .continue_deadline
            .is_some_and(|deadline| Instant::now() < deadline)
        {
            return;
        }
        if self.info.is_none() || self.state != State::Ready || self.setup_busy.is_some() {
            return;
        }
        let args = self.pending_continue.take().unwrap_or_default();
        self.continue_deadline = None;
        crate::autorun::note_continuation(&self.store);
        self.apply_auto_args(&args);
        self.say_toast(text::tr(self.lang, Key::AutoContinuing));
        self.begin_auto();
    }

    /// The person stopped the countdown: Auto does not go on, and what says it was running is taken away.
    pub(super) fn cancel_continuation(&mut self) {
        self.pending_continue = None;
        self.continue_deadline = None;
        if !self.is_preview() {
            let _ = std::fs::remove_file(self.store.root.join("auto_last.txt"));
            let _ = std::fs::remove_file(self.store.root.join("auto_resume.txt"));
        }
        self.say_toast(text::tr(self.lang, Key::AutoContinueStopped));
    }

    /// Seconds left of the countdown, rounded up; none when none is going.
    pub(super) fn continue_seconds_left(&self) -> Option<u64> {
        self.pending_continue.as_ref()?;
        let deadline = self.continue_deadline?;
        let left = deadline.saturating_duration_since(Instant::now());
        Some(left.as_secs() + u64::from(left.subsec_nanos() > 0))
    }

    /// How many tests a plan has; 0 for a search, which has as many as it takes.
    fn tests_of(&self, plan: &Plan) -> u32 {
        if plan.search != Search::Off || plan.order == pbo_core::order::CoreOrder::Pairs {
            return 0;
        }
        let cores = plan.cores_or_all(self.info.as_ref().map_or(0, |i| i.cores));
        cores.len() as u32 * plan.rounds.max(1) * (1 + plan.then.len() as u32)
    }

    /// The longest a plan can take, its rests between the cores included.
    fn longest_seconds(&self, plan: &Plan) -> f64 {
        let (cores, limit) = self
            .info
            .as_ref()
            .map_or((0, -30), |i| (i.cores, i.deepest));
        let rests = (plan.cores_or_all(cores).len() as u64 * u64::from(plan.rounds.max(1)))
            .saturating_sub(1)
            * u64::from(plan.pause);
        (plan.worst_case_seconds(cores, &self.held_map(), &self.knowledge, limit) + rests) as f64
    }

    /// The seconds the run can still take at most.
    pub(super) fn seconds_left(&self) -> Option<i64> {
        self.run_left
            .map(|(since, left)| (left - since.elapsed().as_secs_f64()).max(0.0) as i64)
    }

    /// What each core holds, as the campaign looks at it.
    fn held_map(&self) -> BTreeMap<u32, i32> {
        self.held
            .iter()
            .enumerate()
            .map(|(c, v)| (c as u32, *v))
            .collect()
    }

    /// Auto from its first step, with the end the person chose.
    pub(super) fn begin_auto(&mut self) {
        self.rounds = 0;
        self.next_step_of(self.new_auto());
    }

    /// Auto's next step, as `pbo auto` decides it: it is started, or Auto is over and the result page says how it ended.
    pub(super) fn next_step_of(&mut self, mut auto: campaign::Auto) {
        use campaign::Verdict;
        let Some(view) = self.campaign_view() else {
            return;
        };
        let end = match auto.next(&view.step, &self.held_map()) {
            Verdict::Run => {
                if self.state == State::Finished {
                    self.command(Command::Dismiss);
                }
                self.start_auto();
                // A start that did not happen (no cores) leaves the window ready: there is nothing to go on with.
                if self.state != State::Ready {
                    self.carry = Some(auto);
                }
                return;
            }
            Verdict::NeedsSetup if self.state == State::Ready => {
                self.show_setup = true;
                return;
            }
            Verdict::Done => AutoEnd::Proven,
            Verdict::NeedsSetup | Verdict::Stalled => AutoEnd::NotProven,
        };
        self.auto_end = Some(end);
        // Only when something was run: an Auto that has nothing to do must not switch the computer off.
        if self.state == State::Finished {
            self.auto_is_over(end == AutoEnd::Proven);
        }
    }

    /// A step of Auto has ended: the next step, as `pbo auto` decides it, or the end, which stays on the result page.
    fn carry_on_if_ended(&mut self) {
        if self.carry.is_none() || self.is_preview() {
            return;
        }
        match self.state {
            State::Preparing | State::Running { .. } | State::Stopping => return,
            // Stopped by the person, or a limit: it is for them to look at, not to go on over.
            State::Halted(_) | State::Ready => {
                self.carry = None;
                return;
            }
            State::Finished => {}
        }
        let Some(mut auto) = self.carry.take() else {
            return;
        };
        auto.ended(self.attention != Some(true));
        self.rounds = auto.proven_rounds();
        self.refresh();
        if self.rounds > 0 {
            self.keep_proven();
        }
        self.next_step_of(auto);
    }

    /// The arguments `pbo auto` was started with (the marker file) as the window's own settings.
    fn apply_auto_args(&mut self, args: &[String]) {
        let a = parse_auto_args(args);
        if let Some(i) = a.intensity {
            self.intensity = i;
        }
        if let Some(n) = a.step {
            let default = pbo_core::tuner::step_size(self.intensity.preselected_mode()) as u32;
            self.auto_step = (n != default).then_some(n);
        }
        if let Some(g) = a.guardband {
            self.plan.guardband = g;
        }
        if let Some(n) = a.start {
            self.plan.start = n;
        }
        if a.keep_proving {
            self.at_the_end = AtTheEnd::KeepProving;
        } else if a.shut_down {
            self.at_the_end = AtTheEnd::ShutDown;
        }
        if let Some(cores) = a.cores {
            self.plan.cores = cores;
            self.none_selected = false;
        }
    }

    /// Takes in the result of a setup step that was running.
    fn poll_setup(&mut self) {
        let Some(rx) = &self.setup_busy else {
            return;
        };
        if let Ok(result) = rx.try_recv() {
            self.setup_busy = None;
            self.engine_found = stress::find_prime95().is_some();
            self.ycruncher_found = crate::setup::ycruncher_present();
            self.logon_task = crate::ready::logon_task_installed();
            self.logon_continue = crate::ready::logon_task_continues();
            self.logon_profile = self.store.load_saved_profile().is_some();
            self.setup_problem = result.err();
            let msg = if self.setup_problem.is_none() {
                self.t(Key::SetupDone)
            } else {
                self.t(Key::SetupFailed)
            };
            self.say_toast(msg);
        }
    }

    fn poll_restore(&mut self) {
        let Some(rx) = &self.restore_busy else {
            return;
        };
        if let Ok(code) = rx.try_recv() {
            self.restore_busy = None;
            let msg = if code == 0 {
                self.interrupted = self.store.read_run_state().is_some();
                self.t(Key::Restored)
            } else {
                self.t(Key::RestoreFailed)
            };
            self.say_toast(msg);
            self.refresh();
        }
    }

    fn say_toast(&mut self, text: &str) {
        self.toast = Some((text.to_string(), Instant::now()));
    }

    // ── Drawing ───────────────────────────────────────────────────────────

    /// What `window.json` holds, as one text, to compare.
    fn window_state(&self) -> String {
        format!(
            "{}|{}|{}|{:?}|{:?}|{}|{}|{}",
            self.dark,
            if self.lang == Lang::De { "de" } else { "en" },
            self.intensity.id(),
            self.auto_step,
            self.at_the_end,
            self.restore_point,
            self.webhook,
            self.plan.to_toml()
        )
    }

    fn save_window_if_changed(&mut self) {
        // The previews and the scripted runs leave the person's file alone.
        if self.shot.is_some() {
            return;
        }
        let state = self.window_state();
        if state != self.window_saved {
            let _ = self.store.save_window(&crate::store::WindowFile {
                dark: Some(self.dark),
                language: Some(if self.lang == Lang::De { "de" } else { "en" }.to_string()),
                plan: Some(self.plan.to_toml()),
                intensity: Some(self.intensity.id().to_string()),
                auto_step: self.auto_step,
                keep_proving: Some(self.at_the_end == AtTheEnd::KeepProving),
                shut_down_after: Some(self.at_the_end == AtTheEnd::ShutDown),
                restore_point: Some(self.restore_point),
                webhook: (!self.webhook.trim().is_empty()).then(|| self.webhook.trim().to_string()),
            });
            self.window_saved = state;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.first_frame {
            self.first_frame = false;
            // A window that is started from somewhere else may open behind the game; ask for the front.
            if self.shot.is_none() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        self.poll_worker();
        self.answer_agent();
        if std::mem::take(&mut self.theme_changed) {
            ui::apply(ctx, self.dark);
        }
        self.continue_if_pending();
        if self.pending_continue.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.carry_on_if_ended();
        // A run that ended while the window is behind others: the taskbar says so.
        if let Some(bad) = self.attention.take() {
            if self.shot.is_none() {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(if bad {
                    egui::UserAttentionType::Critical
                } else {
                    egui::UserAttentionType::Informational
                }));
            }
        }
        self.poll_setup();
        self.poll_restore();
        self.poll_crash();
        self.open_processor_if_possible();
        self.save_window_if_changed();
        self.take_shot(ctx);
        self.meet_helper();
        if self.worker.is_none()
            && (self.machine.is_some() || self.link.is_some())
            && self.last_refresh.elapsed() >= IDLE_REFRESH
        {
            self.refresh();
        }

        self.layout(ctx);

        // A short notice that goes away by itself.
        if let Some((text, at)) = &self.toast {
            if at.elapsed() < Duration::from_secs(3) {
                egui::Area::new("toast".into())
                    .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -16.0])
                    .show(ctx, |ui_| {
                        ui::card(ui_, self.dark, None, |ui_| {
                            ui_.label(text);
                        });
                    });
            } else {
                self.toast = None;
            }
        }

        ctx.request_repaint_after(Duration::from_millis(500));
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.scripted_input(raw_input);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // With a helper the run is the helper's: closing the window leaves it going, and a window that started the
        // helper ends it only when nothing is running.
        if let Some(link) = &self.link {
            self.quit.store(true, std::sync::atomic::Ordering::SeqCst);
            if self.started_helper && self.worker.is_none() {
                link.shutdown();
            }
            return;
        }
        // Closing in the middle of a run: stop the engine and put the values back before the process ends.
        if self.worker.is_some() {
            os::request_cancel();
            let deadline = Instant::now() + Duration::from_secs(10);
            while self.worker.is_some() && Instant::now() < deadline {
                self.poll_worker();
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

/// The core that holds `rank` in the processor's own ranking, if there is one.
pub(crate) fn ranked(machine: &Machine, rank: pbo_core::quality::Rank) -> Option<usize> {
    let cppc = machine.cppc();
    pbo_core::quality::core_qualities(machine.cores, cppc.as_deref())
        .into_iter()
        .find(|q| q.rank == rank)
        .map(|q| q.core)
}

/// The window icon: the program's mark, drawn (`pbo-ui/src/icon.rs`); the same picture is built into the executable.
fn icon() -> egui::IconData {
    let size = 128usize;
    egui::IconData {
        rgba: ui::icon::rgba(size),
        width: size as u32,
        height: size as u32,
    }
}

/// What the marker file `auto_last.txt` says (one argument per line), as far as the window can use it.
#[derive(Debug, Default, PartialEq, Eq)]
struct AutoArgs {
    intensity: Option<Intensity>,
    step: Option<u32>,
    guardband: Option<i32>,
    start: Option<u32>,
    cores: Option<Vec<usize>>,
    keep_proving: bool,
    shut_down: bool,
}

fn parse_auto_args(args: &[String]) -> AutoArgs {
    let mut out = AutoArgs::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--intensity" => out.intensity = it.next().and_then(|v| Intensity::from_id(v)),
            "--step" => {
                out.step = it
                    .next()
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|n| (1..=pbo_core::tuner::MAX_STEP as u32).contains(n));
            }
            "--fine" => out.step = Some(1),
            "--keep-proving" => out.keep_proving = true,
            "--shutdown" => out.shut_down = true,
            "--guardband" => {
                out.guardband = it
                    .next()
                    .and_then(|v| v.parse::<i32>().ok())
                    .map(|g| g.clamp(0, 10));
            }
            "--start" => {
                out.start = it
                    .next()
                    .and_then(|v| v.parse::<u32>().ok())
                    .map(|n| n.min(30));
            }
            "--cores" => {
                out.cores = it.next().map(|list| {
                    list.split(',')
                        .filter_map(|c| c.trim().parse().ok())
                        .collect()
                });
            }
            _ => {}
        }
    }
    out
}

/// How Auto ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AutoEnd {
    /// Every core has held under every load.
    Proven,
    /// It ended before that.
    NotProven,
}

/// Set when `pbo resume --continue` opens the window after a crash: it carries Auto on, to the end of the campaign.
static CONTINUE_RUN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The seconds the window counts down before it carries Auto on.
static CONTINUE_COUNTDOWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Instead of carrying on: what the window says when it does not (too many crashes in a row).
static CONTINUE_NOTICE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The window, opened after a crash: it counts down `countdown_seconds`, in the window, and then carries Auto on; or, with a
/// `notice`, it only says why it does not.
pub fn run_continuing(countdown_seconds: u64, notice: Option<String>) -> i32 {
    CONTINUE_COUNTDOWN.store(countdown_seconds, std::sync::atomic::Ordering::SeqCst);
    if let Ok(mut n) = CONTINUE_NOTICE.lock() {
        *n = notice;
    }
    CONTINUE_RUN.store(true, std::sync::atomic::Ordering::SeqCst);
    run()
}

pub fn run() -> i32 {
    os::hide_own_console();
    // Started from a console, the window ends with it: closing that console would end the process at once and leave the core at the
    // value under test. With the handler the run is stopped and the value put back first, as for `pbo run`.
    os::handle_ctrl_c();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PboStudio")
            .with_icon(icon())
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([980.0, 668.0]),
        ..Default::default()
    };
    match eframe::run_native(
        "PboStudio",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    ) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("the window could not be opened: {e}");
            // The console is hidden by now, so without this a person sees nothing at all, or only the graphics
            // driver's own message.
            let lang = if os::ui_language_is_german() {
                Lang::De
            } else {
                Lang::En
            };
            os::error_box("PboStudio", &text::window_failed(lang, &e.to_string()));
            1
        }
    }
}

#[cfg(test)]
mod auto_args_tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    #[test]
    fn the_marker_file_of_a_window_run_is_read_back_whole() {
        let a = parse_auto_args(&lines(
            "--intensity\nfast\n--step\n3\n--guardband\n3\n--start\n20\n--keep-proving\n--cores\n0,4,7",
        ));
        assert!(a.keep_proving && !a.shut_down);
        assert_eq!(a.intensity, Some(Intensity::Fast));
        assert_eq!(a.step, Some(3));
        assert_eq!(a.guardband, Some(3));
        assert_eq!(a.start, Some(20));
        assert_eq!(a.cores, Some(vec![0, 4, 7]));
    }

    #[test]
    fn what_is_missing_or_nonsense_is_left_as_it_is() {
        assert_eq!(parse_auto_args(&[]), AutoArgs::default());
        let a = parse_auto_args(&lines("--step\n9\n--intensity\nwild\n--other\n--cores"));
        assert_eq!(a.step, None);
        assert_eq!(parse_auto_args(&lines("--fine")).step, Some(1));
        assert_eq!(a.intensity, None);
        assert_eq!(a.cores, None);
        // One line with everything on it is not the format: it says nothing.
        assert_eq!(
            parse_auto_args(&lines("--intensity fast --cores 4")),
            AutoArgs::default()
        );
    }

    #[test]
    fn the_numbers_are_kept_inside_their_ranges() {
        let a = parse_auto_args(&lines("--guardband\n99\n--start\n99"));
        assert_eq!(a.guardband, Some(10));
        assert_eq!(a.start, Some(30));
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;

    /// The window without hardware, as the previews draw it, but behaving like the real one. Its folder is its own.
    fn window(tag: &str) -> App {
        let mut app = App::for_preview(&egui::Context::default(), "result", true, true);
        app.shot = None;
        app.store = Store {
            root: std::env::temp_dir().join(format!("pbo-window-{tag}-{}", std::process::id())),
        };
        app
    }

    #[test]
    fn a_run_whose_thread_is_gone_is_over_and_not_shown_as_running_for_ever() {
        let mut app = window("gone");
        app.state = State::Running { phase: 2, core: 1 };
        let (tx, rx) = mpsc::channel::<Event>();
        app.worker = Some(Worker { rx });
        app.poll_worker();
        assert!(app.worker.is_some(), "still running");
        drop(tx);
        app.poll_worker();
        assert!(app.worker.is_none());
        assert_eq!(app.state, State::Finished);
        assert_eq!(app.attention, Some(true));
    }

    #[test]
    fn the_proof_that_went_through_ends_auto_and_says_so_until_it_is_dismissed() {
        for (clean, end) in [(true, AutoEnd::Proven), (false, AutoEnd::NotProven)] {
            let mut app = window("proof");
            let n = app.held.len() as u32;
            // Every core is where the search locks it: the next step is the proof.
            app.knowledge = (0..n)
                .map(|c| {
                    (
                        c,
                        pbo_core::knowledge::CoreKnowledge {
                            best_passed: Some(-30),
                            worst_failed: None,
                        },
                    )
                })
                .collect();
            app.held = vec![-27; n as usize];
            let mut auto = campaign::Auto::default();
            let view = app.campaign_view().unwrap();
            assert_eq!(view.step.stage, campaign::Stage::Confirm);
            assert_eq!(
                auto.next(&view.step, &app.held_map()),
                campaign::Verdict::Run
            );
            auto.ended(clean);
            app.state = State::Finished;
            app.next_step_of(auto);
            assert_eq!(app.auto_end, Some(end));
            assert_eq!(app.state, State::Finished, "the result stays on the screen");
        }
    }

    #[test]
    fn the_clock_of_a_run_counts_all_its_tests_down() {
        let app = window("clock");
        let plan = Plan {
            cores: vec![1, 2],
            seconds_per_test: 180,
            search: Search::Off,
            rounds: 2,
            pause: 10,
            then: vec![pbo_app::plan::Step {
                engine: Engine::YCruncher,
                mode: pbo_core::engine::Prime95Mode::Avx2,
                fft: pbo_core::engine::FftPreset::Smallest,
                light: false,
                game: false,
            }],
            ..Plan::recommended()
        };
        assert_eq!(app.tests_of(&plan), 8);
        assert_eq!(app.longest_seconds(&plan), 8.0 * 180.0 + 3.0 * 10.0);
        let mut app = app;
        app.run_left = Some((Instant::now(), 90.5));
        assert_eq!(app.seconds_left(), Some(90));
        app.run_left = Some((Instant::now() - Duration::from_secs(100), 90.0));
        assert_eq!(app.seconds_left(), Some(0));
        // A search has as many tests as it takes.
        assert_eq!(app.tests_of(&Plan::recommended()), 0);
    }

    #[test]
    fn auto_asks_for_the_second_test_program_too_before_it_starts() {
        let mut app = window("engines");
        assert_ne!(
            app.campaign_view().unwrap().step.action,
            campaign::Action::OpenSetup
        );
        app.ycruncher_found = false;
        app.state = State::Ready;
        app.start_or_go_on_now();
        assert!(app.show_setup);
        assert_eq!(app.state, State::Ready, "nothing was started");
    }
}
