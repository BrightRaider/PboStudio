//! What to run next, and the three-phase campaign built on it (invariant I13).
//!
//! `recommend` has one correct answer at any moment: set up the driver, then an engine, then make the first
//! measuring run, then search the cores that still have room, then confirm. A core has room when it holds a value
//! shallower than where the search would lock it ([`is_open`]); whatever the search knows and this does not is a loop, in
//! which a core the search had just finished still counts as open (first the headroom, then the step). `decide` says whether the campaign runs the
//! next step, is done, has stalled (the same step over the same values twice) or needs setup. Vectors:
//! `spec/vectors/campaign.json`.

use std::collections::BTreeMap;

use crate::knowledge::{CoreKnowledge, Knowledge};
use crate::tuner::{apply_guardband, Headroom};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    InstallDriver,
    InstallEngine,
    Discover,
    Narrow,
    Confirm,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::InstallDriver => "InstallDriver",
            Stage::InstallEngine => "InstallEngine",
            Stage::Discover => "Discover",
            Stage::Narrow => "Narrow",
            Stage::Confirm => "Confirm",
        }
    }

    pub fn from_name(name: &str) -> Option<Stage> {
        [
            Stage::InstallDriver,
            Stage::InstallEngine,
            Stage::Discover,
            Stage::Narrow,
            Stage::Confirm,
        ]
        .into_iter()
        .find(|s| s.name() == name)
    }

    /// 1 to 3 for the three phases of a campaign, 0 for the setup stages.
    pub fn phase_number(self) -> i32 {
        match self {
            Stage::Discover => 1,
            Stage::Narrow => 2,
            Stage::Confirm => 3,
            _ => 0,
        }
    }
}

pub const TOTAL_PHASES: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    OpenSetup,
    ConfigureRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    HeavyFfts,
    RecommendedCombo,
    Overnight,
}

impl Profile {
    pub fn name(self) -> &'static str {
        match self {
            Profile::HeavyFfts => "HeavyFfts",
            Profile::RecommendedCombo => "RecommendedCombo",
            Profile::Overnight => "Overnight",
        }
    }
}

/// The name of the profile a phase runs (for display).
pub fn profile_name_for_phase(phase: i32) -> &'static str {
    crate::estimate::profile_for_phase(phase).name()
}

/// The single recommendation the interface leads with. An empty `cores` means all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextStep {
    pub profile: Profile,
    pub stage: Stage,
    pub use_auto_tuner: bool,
    pub cores: Vec<u32>,
    pub action: Action,
    pub show_profile: bool,
}

impl NextStep {
    fn setup(stage: Stage) -> NextStep {
        NextStep {
            profile: Profile::HeavyFfts,
            stage,
            use_auto_tuner: false,
            cores: Vec::new(),
            action: Action::OpenSetup,
            show_profile: false,
        }
    }

    fn run(profile: Profile, stage: Stage, use_auto_tuner: bool, cores: Vec<u32>) -> NextStep {
        NextStep {
            profile,
            stage,
            use_auto_tuner,
            cores,
            action: Action::ConfigureRun,
            show_profile: true,
        }
    }
}

/// What a core gets back after a run that was cut off. `own` is what it was holding for itself then. A program that was only closed
/// leaves test values and parked cores behind: each gets its own value back, unless it is known to fail at it. After a crash nothing
/// but what is proven is written.
pub fn value_to_put_back(
    known: Option<&CoreKnowledge>,
    own: Option<i32>,
    crashed: bool,
    chip_limit: i32,
    guardband: i32,
) -> Option<i32> {
    let known = known.copied().unwrap_or_default();
    match own.filter(|v| !crashed && !known.is_known_bad(*v)) {
        Some(own) => Some(own),
        None => proven_value(&known, chip_limit, guardband),
    }
}

/// Whether a core still has something to search, for a search in steps of `step`. The search, the campaign and the estimate have
/// to agree on it, so it is said here once.
///
/// * A core that holds a value it is known to fail at is taken back up. At 0 there is nothing to take back: the curve is not
///   what makes it fail.
/// * A core whose edge is known to within one step is locked above the deepest value that held.
/// * Any other core may go down to its floor.
pub fn is_open(
    held: i32,
    known: Option<&CoreKnowledge>,
    chip_limit: i32,
    guardband: i32,
    step: i32,
) -> bool {
    let known = known.copied().unwrap_or_default();
    if known.is_known_bad(held) {
        return held < 0;
    }
    let deepest = match known.best_passed {
        Some(best) if known.is_bracketed(step) => best,
        _ => known.floor_for(chip_limit),
    };
    held > apply_guardband(deepest, guardband)
}

/// What to run now. `margins` holds what each core holds at this moment; a core without an entry holds zero. `step` is how far
/// one step of the search goes.
#[allow(clippy::too_many_arguments)]
pub fn recommend(
    cores: &[u32],
    margins: &BTreeMap<u32, i32>,
    knowledge: &Knowledge,
    chip_limit: i32,
    driver_ready: bool,
    engine_ready: bool,
    headroom: &Headroom,
    step: i32,
) -> NextStep {
    // Setup comes first, and the driver leads because it is the only step that also needs a restart.
    if !driver_ready {
        return NextStep::setup(Stage::InstallDriver);
    }
    if !engine_ready {
        return NextStep::setup(Stage::InstallEngine);
    }

    let open: Vec<u32> = cores
        .iter()
        .copied()
        .filter(|core| {
            let held = margins.get(core).copied().unwrap_or(0);
            is_open(
                held,
                knowledge.get(core),
                chip_limit,
                headroom.of(*core),
                step,
            )
        })
        .collect();

    // Nothing is measured until a core has held somewhere, or has failed at the very value it holds now (a BIOS value
    // that is too aggressive is a measurement too, and the search then takes it back up).
    let nothing_known = knowledge.is_empty()
        || cores.iter().all(|c| {
            let held = margins.get(c).copied().unwrap_or(0);
            knowledge
                .get(c)
                .is_none_or(|k| k.best_passed.is_none() && !k.is_known_bad(held))
        });

    if nothing_known {
        // The first run is a plain validation of whatever is set, alternating both engines.
        NextStep::run(
            Profile::RecommendedCombo,
            Stage::Discover,
            false,
            Vec::new(),
        )
    } else if !open.is_empty() {
        // The search, on the open cores only, and one engine: a core locked in the first phase would never see
        // the second.
        NextStep::run(Profile::HeavyFfts, Stage::Narrow, true, open)
    } else {
        NextStep::run(Profile::Overnight, Stage::Confirm, false, Vec::new())
    }
}

/// The value a failed core is put back to: above the failure, with headroom, never positive.
pub fn back_off_to(knowledge: &CoreKnowledge, chip_limit: i32, guardband: i32) -> i32 {
    (knowledge.floor_for(chip_limit) + guardband.max(0)).min(0)
}

/// What a core is put back to after a crash: where the search would lock it on what is known. With a value on record that
/// held, that is this value plus the headroom, never anything deeper: the counts between it and the failure were never tested.
/// `None` when nothing is known about the core.
pub fn proven_value(knowledge: &CoreKnowledge, chip_limit: i32, guardband: i32) -> Option<i32> {
    match (knowledge.best_passed, knowledge.worst_failed) {
        (Some(best), _) => Some(apply_guardband(best, guardband)),
        (None, Some(_)) => Some(back_off_to(knowledge, chip_limit, guardband)),
        (None, None) => None,
    }
}

/// How many steps one Auto takes at most: the campaign has three, and a core that fails the proof adds two more each time.
const MAX_RUNS: u32 = 12;

/// What a step looked like when it ran: its stage and the values of its cores. Two runs with the same signature
/// changed nothing between them.
pub fn signature(stage: Stage, cores: &[u32], margins: &BTreeMap<u32, i32>) -> String {
    let all: Vec<u32>;
    let cores = if cores.is_empty() {
        all = margins.keys().copied().collect();
        &all[..]
    } else {
        cores
    };
    let values: Vec<String> = cores
        .iter()
        .map(|c| format!("{c}:{}", margins.get(c).copied().unwrap_or(0)))
        .collect();
    format!("{}|{}", stage.name(), values.join(","))
}

/// Where the campaign stands, as far as deciding goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub last_stage: Option<Stage>,
    pub runs_done: u32,
    pub last_signature: String,
}

impl State {
    /// A step has run: what it was, and the values of its cores before it, so the next decision can tell a step that
    /// found something from one that would only run over the same values again.
    pub fn ran(&mut self, stage: Stage, cores: &[u32], margins_before: &BTreeMap<u32, i32>) {
        self.last_stage = Some(stage);
        self.runs_done += 1;
        self.last_signature = signature(stage, cores, margins_before);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    NeedsSetup,
    Run,
    Done,
    Stalled,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Verdict::NeedsSetup => "NeedsSetup",
            Verdict::Run => "Run",
            Verdict::Done => "Done",
            Verdict::Stalled => "Stalled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    pub verdict: Verdict,
    /// The phase to run, 1 to 3, when the verdict is `Run`; otherwise 0.
    pub phase_number: i32,
}

pub fn decide(
    state: &State,
    step: &NextStep,
    margins: &BTreeMap<u32, i32>,
    last_run_clean: bool,
) -> Decision {
    let plain = |verdict| Decision {
        verdict,
        phase_number: 0,
    };

    if step.action == Action::OpenSetup {
        return plain(Verdict::NeedsSetup);
    }

    // The confirmation run is the last thing a campaign does, and passing it is the point of the other two.
    if state.last_stage == Some(Stage::Confirm) && last_run_clean && state.runs_done > 0 {
        return plain(Verdict::Done);
    }

    // A step that would run over exactly the values the last one ran over has nothing new to find.
    if state.runs_done > 0 && signature(step.stage, &step.cores, margins) == state.last_signature {
        return plain(Verdict::Stalled);
    }

    Decision {
        verdict: Verdict::Run,
        phase_number: step.stage.phase_number(),
    }
}

/// One Auto, from its first step to its end: what it has done so far, and whether there is a next step. `pbo auto`, the window
/// and the simulation in the tests of `search` all go through this one, so that what is tested is what runs. Each of them asks
/// [`recommend`] for a step, asks [`Auto::next`] whether to take it, takes it, and says [`Auto::ended`].
#[derive(Debug, Clone, Default)]
pub struct Auto {
    state: State,
    /// The step that is running: its stage, its cores and the values before it.
    running: Option<(Stage, Vec<u32>, BTreeMap<u32, i32>)>,
    last_failed: bool,
    /// Go on proving after the proof has passed, round after round, until someone stops it or a core fails.
    keep_proving: bool,
    /// The rounds of the proof every core has passed, with the values the cores hold now.
    proven_rounds: u32,
    /// The rounds of the proof that were run on top of the first, which do not count towards `MAX_RUNS`.
    on_top: u32,
}

impl Auto {
    /// One that does not end with the first proof that passes.
    pub fn keep_proving() -> Auto {
        Auto {
            keep_proving: true,
            ..Auto::default()
        }
    }

    /// The proof goes on after Auto has ended; `rounds` were passed before with the values the cores hold.
    pub fn go_on_proving(rounds: u32) -> Auto {
        Auto {
            proven_rounds: rounds,
            ..Auto::keep_proving()
        }
    }

    /// The rounds of the proof every core has passed since a value was last changed.
    pub fn proven_rounds(&self) -> u32 {
        self.proven_rounds
    }

    /// Whether `step` is to be run over the values in `held`. With `Verdict::Run` it counts as running from here on. More steps
    /// than `MAX_RUNS` are a campaign that does not get anywhere.
    pub fn next(&mut self, step: &NextStep, held: &BTreeMap<u32, i32>) -> Verdict {
        let verdict = decide(&self.state, step, held, !self.last_failed).verdict;
        let once_more = verdict == Verdict::Done && self.keep_proving;
        if verdict != Verdict::Run && !once_more {
            return verdict;
        }
        // A round more of the proof is no sign of getting nowhere.
        self.on_top += u32::from(once_more);
        if !once_more && self.state.runs_done.saturating_sub(self.on_top) >= MAX_RUNS {
            return Verdict::Stalled;
        }
        self.running = Some((step.stage, step.cores.clone(), held.clone()));
        Verdict::Run
    }

    /// The step that was running has ended, with every core through it (`clean`) or not.
    pub fn ended(&mut self, clean: bool) {
        if let Some((stage, cores, before)) = self.running.take() {
            self.state.ran(stage, &cores, &before);
            match (stage, clean) {
                (Stage::Confirm, true) => self.proven_rounds += 1,
                _ => self.proven_rounds = 0,
            }
        }
        self.last_failed = !clean;
    }

    /// Whether the last step went through.
    pub fn last_clean(&self) -> bool {
        !self.last_failed
    }
}
