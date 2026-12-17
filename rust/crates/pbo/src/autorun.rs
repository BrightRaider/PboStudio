//! `pbo auto`: the campaign of the window's Auto, on the command line, and what carries it on after a crash.
//!
//! The window leads the person through three phases (check what the values hold, search the cores that have room, prove
//! the result under every load) and asks the campaign for the next step each time. This does the same without a
//! window: it asks `campaign::recommend` what to run, runs it with `run` or `tune`, and asks again, until the campaign
//! says it is done, has stalled or needs the driver or a test program. It writes down how it was started, so that
//! `pbo resume --continue` can take it up again after the machine has crashed and come back: after a countdown the
//! person can cancel, and never more than a few times in a row, so that a core that keeps taking the machine down
//! cannot cause an endless loop.

use std::collections::BTreeMap;
use std::path::PathBuf;

use pbo_app::plan::{Engine, Plan, Search};
use pbo_core::auto::Intensity;
use pbo_core::campaign::{self, Verdict};
use pbo_core::tuner;
use pbo_os as os;

use crate::commands::{self, Options};
use crate::store::Store;
use crate::stress::EngineKind;

/// How many automatic continuations in a row after crashes before it stops and waits for the person.
pub const MAX_RESUMES_IN_A_ROW: u32 = 3;
/// After this long without a crash the count of continuations starts again.
const RESUME_WINDOW_SECONDS: i64 = 12 * 3600;
/// The default countdown before a continuation, in seconds.
pub const DEFAULT_COUNTDOWN_SECONDS: u64 = 60;
/// How long Windows has to be up before Auto goes on. Two unexpected shutdowns, each within two minutes of a start, and the next
/// start goes into Automatic Repair instead of Windows: a core that fails at once must not bring that about.
const UP_BEFORE_GOING_ON_SECONDS: u64 = 180;

/// The countdown: what was asked for, and longer when Windows has only just started.
fn countdown(asked: u64, up_seconds: u64) -> u64 {
    asked.max(UP_BEFORE_GOING_ON_SECONDS.saturating_sub(up_seconds))
}

/// What Auto does besides its steps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Extras {
    /// Go on proving, round after round, until it is stopped or a core fails.
    keep_proving: bool,
    /// Switch the computer off at the end.
    shut_down: bool,
    /// The person's own address for a message at the end.
    webhook: Option<String>,
}

fn file(store: &Store, name: &str) -> PathBuf {
    store.root.join(name)
}

/// Writes down how Auto was started. The folder is made first: on a machine where nothing has been saved yet it is not
/// there, and a marker that is not written means that nothing carries Auto on after a crash (a forced restart showed it).
pub(crate) fn write_marker(store: &Store, args: &[String]) {
    let _ = std::fs::create_dir_all(&store.root);
    let _ = std::fs::write(file(store, "auto_last.txt"), args.join("\n"));
}

/// `pbo auto [--intensity fast|normal|thorough] [--keep-proving] [--shutdown] [--webhook URL] [options of run and tune]`.
pub fn auto(args: &[String]) -> i32 {
    let mut extras = Extras::default();
    let mut intensity = Intensity::Fast;
    let mut rest: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--intensity" {
            match it.next().and_then(|v| Intensity::from_id(v)) {
                Some(i) => intensity = i,
                None => {
                    eprintln!("--intensity takes fast, normal or thorough");
                    return 2;
                }
            }
        } else if a == "--keep-proving" {
            extras.keep_proving = true;
        } else if a == "--shutdown" {
            extras.shut_down = true;
        } else if a == "--webhook" {
            match it.next().filter(|u| crate::around::is_web_address(u)) {
                Some(url) => extras.webhook = Some(url.clone()),
                None => {
                    eprintln!("--webhook takes an address that begins with https://");
                    return 2;
                }
            }
        } else {
            rest.push(a.clone());
        }
    }
    let o = match commands::parse(&rest) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let unused = ignored_options(&rest);
    if !unused.is_empty() {
        println!(
            "Not used by Auto, which brings its own tests: {}",
            unused.join(" ")
        );
    }
    // Ctrl+C and closing the console stop the test and put the value back instead of ending the program at once.
    os::handle_ctrl_c();
    let store = Store::beside_program();
    if let Some((old, new)) =
        store.set_aside_if_changed(&os::bios_version().unwrap_or_default(), &os::brand_string())
    {
        println!("The BIOS or the processor changed since the values were learned ({old}, now {new}): what was learned is set aside and the cores are measured again.");
    }
    // How it was started, for the continuation after a crash.
    write_marker(&store, args);
    let named_step = rest.iter().any(|a| a == "--fine" || a == "--step");
    let code = drive(&o, intensity, named_step, &extras);
    // The file that says how it was started is there only while it runs: a crash leaves it behind, and that is what lets
    // `pbo resume --continue` tell a run that was cut off from one that ended. The same goes for the count of
    // continuations in a row: a run that ends by itself, however it ends, was not taken down.
    let _ = std::fs::remove_file(file(&store, "auto_resume.txt"));
    let _ = std::fs::remove_file(file(&store, "auto_last.txt"));
    code
}

/// Options of `run` and `tune` that Auto does not use, because each of its steps says itself what is run and for how long. They
/// are named, not dropped in silence.
fn ignored_options(args: &[String]) -> Vec<&str> {
    const NOT_USED: [&str; 11] = [
        "--seconds",
        "--engine",
        "--mode",
        "--fft",
        "--then",
        "--rounds",
        "--smt",
        "--transient",
        "--order",
        "--isolate",
        "--together",
    ];
    args.iter()
        .map(String::as_str)
        .filter(|a| NOT_USED.contains(a))
        .collect()
}

/// The test programs Auto needs and cannot find. Both: its first and its last step use each of them.
pub(crate) fn missing_engines() -> Vec<&'static str> {
    let mut missing = Vec::new();
    if !crate::setup::prime95_present() {
        missing.push("Prime95");
    }
    if !crate::setup::ycruncher_present() {
        missing.push("y-cruncher");
    }
    missing
}

/// The plan every step of the campaign is made from: the person's options, and the steps of the intensity unless they
/// named their own.
fn base_plan(o: &Options, intensity: Intensity, named_step: bool) -> Plan {
    let mut plan = Plan::recommended();
    plan.cores = o.cores.clone().unwrap_or_default();
    plan.engine = match o.engine {
        EngineKind::Prime95 => Engine::Prime95,
        EngineKind::YCruncher => Engine::YCruncher,
    };
    plan.smt = o.smt;
    plan.guardband = o.guardband;
    plan.start = o.start.unwrap_or(0);
    plan.transient = o.transient;
    plan.on_error = o.on_error;
    plan.order = o.order;
    plan.notify = o.notify;
    plan.yc_set = o.yc_set;
    let mode = if named_step {
        o.mode
    } else {
        intensity.preselected_mode()
    };
    plan.search = Search::stepping(tuner::step_size(mode) as u32);
    plan
}

/// The end of Auto, however it came: what is kept, who is told, and whether the computer goes off.
fn end(extras: &Extras, cores: &[u32], rounds: u32, proven: bool) {
    let store = Store::beside_program();
    let Ok(machine) = commands::open_machine() else {
        return;
    };
    let result = crate::around::Result {
        cpu: machine.brand.clone(),
        values: machine.read_margins().unwrap_or_default(),
        cores: cores.iter().map(|c| *c as usize).collect(),
        rounds: if proven { rounds.max(1) } else { 0 },
        at: crate::around::now_text(),
    };
    if proven && crate::around::proven(&store, &result) {
        println!("The profile for every start of Windows now holds these values.");
    }
    let sent = crate::around::message(
        extras.webhook.as_deref(),
        &crate::around::end_message(&result, proven),
    );
    if let Some(thread) = sent {
        let _ = thread.join();
    }
    if extras.shut_down && !os::cancelled() && crate::around::shut_down() {
        println!(
            "The computer goes off in {} seconds; `shutdown /a` calls it back.",
            crate::around::SHUTDOWN_SECONDS
        );
    }
}

fn drive(o: &Options, intensity: Intensity, named_step: bool, extras: &Extras) -> i32 {
    let base = base_plan(o, intensity, named_step);
    let mut auto = if extras.keep_proving {
        campaign::Auto::keep_proving()
    } else {
        campaign::Auto::default()
    };
    println!(
        "Auto, {} (steps of {}, safety {}).",
        intensity.id(),
        base.search.step_size().unwrap_or(3),
        base.guardband
    );
    let missing = missing_engines();
    let step_size = base.search.step_size().unwrap_or(3) as i32;
    loop {
        if os::cancelled() {
            println!("Auto cancelled.");
            return 130;
        }
        // What the campaign looks at: what each core holds, what is on record, and whether anything is missing.
        let (cores, held, knowledge, chip_limit, headroom) = {
            let machine = match commands::open_machine() {
                Ok(m) => m,
                Err(c) => return c,
            };
            let selected = match commands::chosen_cores(&machine, &o.cores) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("{e}");
                    return 2;
                }
            };
            let held_now = machine.read_margins().unwrap_or_default();
            let held: BTreeMap<u32, i32> = held_now
                .iter()
                .enumerate()
                .map(|(c, v)| (c as u32, *v))
                .collect();
            let store = Store::beside_program();
            let (knowledge, _) = store.load_knowledge();
            let chip_limit =
                pbo_core::depth::effective(machine.family.start_depth, None, &held_now, None);
            (
                selected.into_iter().map(|c| c as u32).collect::<Vec<u32>>(),
                held,
                knowledge,
                chip_limit,
                commands::headroom(&machine, o.guardband),
            )
        };
        let step = campaign::recommend(
            &cores,
            &held,
            &knowledge,
            chip_limit,
            true,
            missing.is_empty(),
            &headroom,
            step_size,
        );
        match auto.next(&step, &held) {
            Verdict::NeedsSetup => {
                eprintln!(
                    "Auto needs both test programs; missing: {}. `pbo setup all` installs them.",
                    missing.join(", ")
                );
                return 1;
            }
            Verdict::Done => {
                println!(
                    "Auto is done: {} held under every load.",
                    pbo_app::text::who(
                        pbo_app::text::Lang::En,
                        &cores.iter().map(|c| *c as usize).collect::<Vec<_>>(),
                        held.len()
                    )
                );
                end(extras, &cores, auto.proven_rounds(), true);
                return 0;
            }
            Verdict::Stalled => {
                println!("{}", stalled_text(auto.last_clean()));
                end(extras, &cores, 0, false);
                return 1;
            }
            Verdict::Run => {}
        }
        let phase = step.stage.phase_number().max(1);
        let round = if step.stage == campaign::Stage::Confirm {
            crate::around::next_proof_round(&Store::beside_program())
        } else {
            0
        };
        let Some(plan) = Plan::campaign_step(&step, &base, intensity, round) else {
            eprintln!("no test list '{}'", step.profile.name());
            return 1;
        };
        println!(
            "Auto, phase {phase} of {}: {} on cores {:?}.",
            campaign::TOTAL_PHASES,
            step.profile.name(),
            if plan.cores.is_empty() {
                cores.iter().map(|c| *c as usize).collect()
            } else {
                plan.cores.clone()
            }
        );
        let mut options = Options::from_plan(&plan);
        options.yc_tests = o.yc_tests.clone();
        options.yc_memory_mb = o.yc_memory_mb;
        options.pause = o.pause;
        options.restore_point = o.restore_point;
        let code = if plan.search != Search::Off {
            commands::tune_with(&options, None)
        } else {
            commands::run_with(&options, None)
        };
        if os::cancelled() {
            // Stopped in the middle of a step; the rounds of the proof before it still stand.
            match auto.proven_rounds() {
                0 => println!("Auto cancelled."),
                n => println!("Auto stopped: every core held in {n} round(s) of the proof."),
            }
            return 130;
        }
        auto.ended(code == 0);
        if extras.keep_proving && auto.proven_rounds() > 0 {
            println!(
                "Every core has held in {} round(s) of the proof; going on until it is stopped.",
                auto.proven_rounds()
            );
            keep_round(&cores, auto.proven_rounds());
        }
    }
}

/// A round of the proof has passed and the next one is about to start: what is proven by now is kept, whatever happens next.
fn keep_round(cores: &[u32], rounds: u32) {
    let Ok(machine) = commands::open_machine() else {
        return;
    };
    let result = crate::around::Result {
        cpu: machine.brand.clone(),
        values: machine.read_margins().unwrap_or_default(),
        cores: cores.iter().map(|c| *c as usize).collect(),
        rounds,
        at: crate::around::now_text(),
    };
    crate::around::proven(&Store::beside_program(), &result);
}

/// Why Auto ends before its proof is complete. Not a success: no core has been proven.
fn stalled_text(last_clean: bool) -> &'static str {
    if last_clean {
        "Auto stopped before its end: the next step would run over the same values as the last one, so it would find nothing new. The values are not proven."
    } else {
        "Auto stopped before its end: the last step did not go through (the lines above say why), and running it again over the same values would change nothing. The values are not proven."
    }
}

/// Cancels a continuation that is counting down (`pbo resume --cancel`, or the window).
pub fn cancel_continuation() -> i32 {
    let store = Store::beside_program();
    match std::fs::write(file(&store, "auto_cancel"), "cancel") {
        Ok(()) => {
            println!("A continuation that is counting down will not start.");
            0
        }
        Err(e) => {
            eprintln!("could not write the cancel file: {e}");
            1
        }
    }
}

/// The count of continuations in a row and when the first of them was, as `count unix_seconds`.
fn read_resumes(store: &Store) -> (u32, i64) {
    let text = std::fs::read_to_string(file(store, "auto_resume.txt")).unwrap_or_default();
    let mut parts = text.split_whitespace();
    let count = parts.next().and_then(|c| c.parse().ok()).unwrap_or(0);
    let since = parts.next().and_then(|c| c.parse().ok()).unwrap_or(0);
    (count, since)
}

/// Why Auto does not go on by itself after a crash.
#[derive(Debug, PartialEq, Eq)]
pub enum NoContinuation {
    /// No Auto run was going when the machine went down: nothing to carry on.
    NoRun,
    /// It was carried on too often in a row; the person is to look at it.
    TooOften(String),
}

/// How the last Auto run was started (the marker file), when it may be carried on: it must be there, and a crash must not
/// have taken the machine down too many times in a row. A core that keeps doing that is for the person to look at.
pub fn continuation_args(store: &Store) -> Result<Vec<String>, NoContinuation> {
    let Ok(text) = std::fs::read_to_string(file(store, "auto_last.txt")) else {
        return Err(NoContinuation::NoRun);
    };
    let (count, _) = current_resumes(store);
    if count >= MAX_RESUMES_IN_A_ROW {
        return Err(NoContinuation::TooOften(format!(
            "Auto has already been carried on {count} times after crashes. It does not go on by itself again: look at `pbo whea` and `pbo knowledge`, then start it by hand."
        )));
    }
    Ok(text
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect())
}

/// The count of continuations in a row and when the first was; a count that is older than the window starts again.
fn current_resumes(store: &Store) -> (u32, i64) {
    let now = crate::store::now_unix();
    let (count, since) = read_resumes(store);
    if count == 0 || now - since > RESUME_WINDOW_SECONDS {
        (0, now)
    } else {
        (count, since)
    }
}

/// A continuation is starting: one more in a row.
pub fn note_continuation(store: &Store) {
    let (count, since) = current_resumes(store);
    let _ = std::fs::write(
        file(store, "auto_resume.txt"),
        format!("{} {since}", count + 1),
    );
}

/// Whether the person asked to stop a continuation that is counting down (`pbo resume --cancel`); the request is used up.
pub fn cancel_requested(store: &Store) -> bool {
    let cancel = file(store, "auto_cancel");
    let asked = cancel.exists();
    if asked {
        let _ = std::fs::remove_file(&cancel);
    }
    asked
}

/// After a crash, when `pbo resume --continue` has put the proven values back: PboStudio opens, in this very process (no
/// second program is started, and no console stays: that is a window the person sees), counts down in the window, where it
/// can be stopped, and carries the campaign on. Returns whether it went on.
pub fn continue_after_crash(countdown_seconds: u64) -> bool {
    let store = Store::beside_program();
    match continuation_args(&store) {
        Err(NoContinuation::NoRun) => false,
        Err(NoContinuation::TooOften(message)) => {
            // The window opens to say so; nothing is started.
            crate::gui::run_continuing(0, Some(message));
            false
        }
        Ok(args) => {
            let _ = std::fs::remove_file(file(&store, "auto_cancel"));
            let countdown_seconds = countdown(countdown_seconds, os::uptime_ms() / 1000);
            if crate::gui::run_continuing(countdown_seconds, None) == 0 {
                true
            } else {
                // No window (no desktop, or it could not be opened): it goes on here, as `pbo auto`.
                for _ in 0..countdown_seconds {
                    if cancel_requested(&store) {
                        return false;
                    }
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
                note_continuation(&store);
                auto(&args) == 0
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(extra: &[&str]) -> Options {
        let args: Vec<String> = extra.iter().map(|s| s.to_string()).collect();
        commands::parse(&args).unwrap()
    }

    #[test]
    fn the_steps_are_those_of_the_intensity_unless_the_person_named_their_own() {
        let o = options(&[]);
        assert_eq!(
            base_plan(&o, Intensity::Fast, false).search,
            Search::Step(5)
        );
        assert_eq!(
            base_plan(&o, Intensity::Thorough, false).search,
            Search::Fine
        );
        let o = options(&["--step", "2"]);
        assert_eq!(base_plan(&o, Intensity::Fast, true).search, Search::Step(2));
        let o = options(&["--fine"]);
        assert_eq!(base_plan(&o, Intensity::Normal, true).search, Search::Fine);
    }

    #[test]
    fn auto_never_goes_on_before_windows_has_been_up_for_three_minutes() {
        assert_eq!(countdown(60, 25), 155);
        assert_eq!(countdown(60, 150), 60);
        assert_eq!(countdown(0, 5000), 0);
        assert_eq!(countdown(600, 25), 600);
    }

    #[test]
    fn what_auto_does_not_use_is_named() {
        let args: Vec<String> = ["--cores", "1", "--smt", "--seconds", "20"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(ignored_options(&args), vec!["--smt", "--seconds"]);
        assert!(ignored_options(&["--step".to_string(), "3".to_string()]).is_empty());
    }

    #[test]
    fn the_safety_the_start_and_the_cores_go_into_every_step_of_the_campaign() {
        let o = options(&[
            "--guardband",
            "4",
            "--start",
            "20",
            "--cores",
            "1,4",
            "--quiet",
        ]);
        let plan = base_plan(&o, Intensity::Fast, false);
        assert_eq!(plan.guardband, 4);
        assert_eq!(plan.start, 20);
        assert_eq!(plan.cores, vec![1, 4]);
        assert!(!plan.notify);
    }

    #[test]
    fn the_marker_is_written_even_where_the_folder_does_not_exist_yet() {
        let dir = std::env::temp_dir()
            .join(format!("pbo-marker-{}", std::process::id()))
            .join("runs");
        let store = Store { root: dir.clone() };
        assert!(!dir.exists());
        write_marker(&store, &["--intensity".to_string(), "fast".to_string()]);
        assert_eq!(
            std::fs::read_to_string(dir.join("auto_last.txt")).unwrap(),
            "--intensity\nfast"
        );
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn the_count_of_continuations_is_read_from_its_file_and_a_missing_file_is_none() {
        let dir = std::env::temp_dir().join(format!("pbo-autorun-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store { root: dir.clone() };
        assert_eq!(read_resumes(&store), (0, 0));
        std::fs::write(dir.join("auto_resume.txt"), "2 1793872800").unwrap();
        assert_eq!(read_resumes(&store), (2, 1_793_872_800));
        std::fs::write(dir.join("auto_resume.txt"), "garbage").unwrap();
        assert_eq!(read_resumes(&store), (0, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_continuation_needs_the_marker_and_stops_after_three_in_a_row() {
        let dir = std::env::temp_dir().join(format!("pbo-continue-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store { root: dir.clone() };
        assert_eq!(continuation_args(&store), Err(NoContinuation::NoRun));
        std::fs::write(dir.join("auto_last.txt"), "--intensity\nfast\n--cores\n4").unwrap();
        assert_eq!(
            continuation_args(&store).unwrap(),
            vec!["--intensity", "fast", "--cores", "4"]
        );
        // Each continuation that starts is counted; the fourth in a row is refused.
        for _ in 0..MAX_RESUMES_IN_A_ROW {
            assert!(continuation_args(&store).is_ok());
            note_continuation(&store);
        }
        assert!(matches!(
            continuation_args(&store),
            Err(NoContinuation::TooOften(_))
        ));
        // A count older than the window starts again.
        std::fs::write(dir.join("auto_resume.txt"), "3 1000").unwrap();
        assert!(continuation_args(&store).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_cancel_request_is_seen_once() {
        let dir = std::env::temp_dir().join(format!("pbo-cancel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store { root: dir.clone() };
        assert!(!cancel_requested(&store));
        std::fs::write(dir.join("auto_cancel"), "cancel").unwrap();
        assert!(cancel_requested(&store));
        assert!(!cancel_requested(&store));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
