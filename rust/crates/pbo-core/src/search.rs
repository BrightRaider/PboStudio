//! The search for one core's value, as a loop that knows nothing about hardware (invariants I1, I11, I14).
//!
//! The steps themselves are `tuner::next_step`; this is the loop around them: set a value and read it back, test it,
//! remember what happened, ask for the next step, stop when the core locks. The processor, the test and the memory are
//! behind [`Rig`], so the whole walk can be run against a simulated core and checked: a value that already failed is
//! never offered again, a test that did not run changes nothing, a value the processor does not keep becomes the limit,
//! and a cancelled search ends without a guess.

use crate::depth;
use crate::knowledge::CoreKnowledge;
use crate::tuner::{self, CoreState, Mode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestResult {
    Pass,
    Fail,
    /// The test did not run properly; it says nothing about the value.
    Inconclusive,
    Cancelled,
}

/// What the search needs from the outside.
pub trait Rig {
    /// Writes a value and returns what the processor holds afterwards.
    fn set(&mut self, core: usize, margin: i32) -> Result<i32, String>;
    /// Tests the core at the value it holds now.
    fn test(&mut self, core: usize, margin: i32) -> TestResult;
    /// Puts the result into the memory (and says it). Called for every result except `Cancelled`.
    fn record(&mut self, core: usize, margin: i32, result: TestResult);
    /// The processor does not take `margin`: remembered like a failure, so that nothing this deep is asked for again and the
    /// campaign knows that the core is at its end.
    fn refused(&mut self, core: usize, margin: i32);
    fn knowledge(&self, core: usize) -> CoreKnowledge;
    fn say(&mut self, text: &str);
    fn cancelled(&self) -> bool;
}

#[derive(Debug, Clone)]
pub struct Params {
    /// What the family starts out allowed to try (`families::Family::start_depth`).
    pub model_limit: i32,
    /// What every core held before the search, as evidence of what the processor accepts.
    pub held_before: Vec<i32>,
    pub deepest: i32,
    pub shallowest: i32,
    pub mode: Mode,
    /// Headroom for this core, extra for the preferred ones included.
    pub guardband: i32,
    /// Where a first attempt should reach, and what the core holds now.
    pub suggested_start: i32,
    pub held_now: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Search {
    /// The core is locked at this value (not yet written: the caller writes it and checks it).
    Locked(i32),
    Unfinished(Why),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Cancelled,
    CannotSet,
    TestsDidNotRun,
    TooManySteps,
}

const MAX_STEPS: u32 = 60;
const MAX_INCONCLUSIVE: u32 = 3;

pub fn search_core(rig: &mut dyn Rig, core: usize, p: &Params) -> Search {
    let proven = rig.knowledge(core);
    let chip_limit = depth::effective(p.model_limit, None, &p.held_before, None);
    let top = p.shallowest.min(0);
    // A core that failed at 0 has its floor above 0: there is nowhere to go, and 0 is what is tested.
    let floor = proven.floor_for(chip_limit).max(p.deepest).min(top);

    // Start from the undervolt the core is known to hold, else from where a first attempt should reach.
    let good = proven.undervolt_passed();
    let first = if p.held_now < 0 {
        p.held_now
    } else {
        p.suggested_start
    };
    let mut state = CoreState {
        last_known_good: good,
        ascending: false,
    };
    let from = match (good, proven.worst_failed) {
        (Some(good), _) => good,
        // It failed there before (the machine may have gone down with it) and nothing has held: one step up, and on the way up
        // the first value that holds is the one, exactly as without the crash in between.
        (None, Some(bad)) if first <= bad + tuner::step_size(p.mode) => {
            state.ascending = true;
            bad + tuner::step_size(p.mode)
        }
        (None, _) => first,
    };
    let mut margin = from.clamp(floor, top);

    let mut tests = 0u32;
    let mut inconclusive = 0u32;
    // Whether any write of this search has been kept: only then is a value that is not kept the processor saying where its limit is.
    let mut a_write_stuck = false;

    loop {
        if rig.cancelled() {
            return Search::Unfinished(Why::Cancelled);
        }
        let mut held = match rig.set(core, margin) {
            Ok(h) => h,
            Err(e) => {
                rig.say(&format!("core {core:2}: cannot set {margin}: {e}"));
                return Search::Unfinished(Why::CannotSet);
            }
        };
        if held != margin {
            // The read may have raced the write: once more before anything is concluded from it.
            if let Ok(again) = rig.set(core, margin) {
                held = again;
            }
        }
        if held != margin {
            rig.say(&format!(
                "core {core:2}: asked for {margin}, the processor keeps {held}"
            ));
            if held < margin || !a_write_stuck {
                // It holds something deeper than was asked for, or has not taken a single value: the writes do not work here,
                // and a test would prove something about a value the core does not hold.
                return Search::Unfinished(Why::CannotSet);
            }
            // That is as deep as it goes. What it keeps is what gets tested, and the next count is out of reach.
            rig.refused(core, held - 1);
            margin = held;
        } else {
            a_write_stuck = true;
        }

        let result = rig.test(core, margin);
        tests += 1;
        match result {
            TestResult::Cancelled => return Search::Unfinished(Why::Cancelled),
            TestResult::Inconclusive => {
                // A test that did not run says nothing about the value. Try again; after a few tries give up on this
                // core rather than move on a guess.
                rig.record(core, margin, result);
                inconclusive += 1;
                if inconclusive >= MAX_INCONCLUSIVE {
                    return Search::Unfinished(Why::TestsDidNotRun);
                }
                continue;
            }
            TestResult::Pass | TestResult::Fail => {}
        }
        let passed = result == TestResult::Pass;
        rig.record(core, margin, result);

        let max_limit = rig.knowledge(core).floor_for(chip_limit).max(p.deepest);
        let step = tuner::next_step(margin, passed, p.mode, max_limit, state, p.guardband);
        state = step.state;
        if step.locked {
            return Search::Locked(step.next_margin);
        }
        margin = step.next_margin;
        if tests > MAX_STEPS {
            rig.say(&format!("core {core:2}: too many steps; stopping here"));
            return Search::Unfinished(Why::TooManySteps);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::{self, Knowledge};
    use std::collections::BTreeMap;

    /// A simulated core: it holds up at any value at or above `threshold` and fails below it. The processor keeps at
    /// most `keeps_to` deep.
    struct Sim {
        threshold: i32,
        keeps_to: i32,
        knowledge: Knowledge,
        offered: Vec<i32>,
        tested: Vec<i32>,
        inconclusive_for: u32,
        cancel_after: Option<usize>,
        said: Vec<String>,
        held: i32,
        /// A failure takes the machine down: it is on record, and the search is gone.
        stop_at_a_failure: bool,
        down: bool,
    }

    impl Sim {
        fn new(threshold: i32) -> Sim {
            Sim {
                threshold,
                keeps_to: -50,
                knowledge: Knowledge::new(),
                offered: Vec::new(),
                tested: Vec::new(),
                inconclusive_for: 0,
                cancel_after: None,
                said: Vec::new(),
                held: 0,
                stop_at_a_failure: false,
                down: false,
            }
        }
    }

    impl Rig for Sim {
        fn set(&mut self, _core: usize, margin: i32) -> Result<i32, String> {
            self.offered.push(margin);
            self.held = margin.max(self.keeps_to);
            Ok(self.held)
        }
        fn test(&mut self, _core: usize, margin: i32) -> TestResult {
            if self.cancel_after.is_some_and(|n| self.tested.len() >= n) {
                return TestResult::Cancelled;
            }
            if self.inconclusive_for > 0 {
                self.inconclusive_for -= 1;
                return TestResult::Inconclusive;
            }
            self.tested.push(margin);
            if margin >= self.threshold {
                TestResult::Pass
            } else {
                TestResult::Fail
            }
        }
        fn record(&mut self, core: usize, margin: i32, result: TestResult) {
            match result {
                TestResult::Pass => {
                    knowledge::record_pass(&mut self.knowledge, core as u32, margin)
                }
                TestResult::Fail => {
                    self.down = self.stop_at_a_failure && margin < 0;
                    knowledge::record_failure(&mut self.knowledge, core as u32, margin)
                }
                _ => {}
            }
        }
        fn refused(&mut self, core: usize, margin: i32) {
            knowledge::record_failure(&mut self.knowledge, core as u32, margin);
        }
        fn knowledge(&self, core: usize) -> CoreKnowledge {
            self.knowledge
                .get(&(core as u32))
                .copied()
                .unwrap_or_default()
        }
        fn say(&mut self, text: &str) {
            self.said.push(text.to_string());
        }
        fn cancelled(&self) -> bool {
            self.down
        }
    }

    fn params(guardband: i32) -> Params {
        Params {
            model_limit: -30,
            held_before: vec![-10],
            deepest: -30,
            shallowest: 0,
            mode: Mode::Coarse,
            guardband,
            suggested_start: -15,
            held_now: -15,
        }
    }

    #[test]
    fn a_core_that_fails_after_passing_settles_back_without_testing_the_failure_again() {
        let mut sim = Sim::new(-26);
        let r = search_core(&mut sim, 0, &params(3));
        // -15 -18 -21 -24 hold, -27 fails; the core settles on what it proved, with headroom.
        assert_eq!(sim.tested, vec![-15, -18, -21, -24, -27]);
        assert_eq!(r, Search::Locked(-21));
        assert_eq!(sim.knowledge[&0].best_passed, Some(-24));
        assert_eq!(sim.knowledge[&0].worst_failed, Some(-27));
    }

    #[test]
    fn a_core_that_holds_to_the_limit_locks_above_the_limit() {
        let mut sim = Sim::new(-100);
        let r = search_core(&mut sim, 0, &params(3));
        assert_eq!(*sim.tested.last().unwrap(), -30);
        assert_eq!(r, Search::Locked(-27));
    }

    #[test]
    fn a_core_that_fails_at_once_climbs_and_locks_at_the_first_value_that_holds() {
        let mut sim = Sim::new(-5);
        let r = search_core(&mut sim, 0, &params(3));
        assert_eq!(sim.tested, vec![-15, -12, -9, -6, -3]);
        assert_eq!(r, Search::Locked(0));
        assert_eq!(sim.knowledge[&0].worst_failed, Some(-6));
    }

    #[test]
    fn a_value_that_failed_before_is_never_offered_again() {
        let mut sim = Sim::new(-26);
        sim.knowledge.insert(
            0,
            CoreKnowledge {
                best_passed: Some(-24),
                worst_failed: Some(-27),
            },
        );
        let r = search_core(&mut sim, 0, &params(3));
        assert!(sim.offered.iter().all(|m| *m > -27), "{:?}", sim.offered);
        assert!(matches!(r, Search::Locked(_)));
    }

    #[test]
    fn whatever_the_core_can_take_no_failed_value_is_ever_offered_twice_or_below_a_failure() {
        // Every threshold and both step sizes, from a few starting points. This is invariant I1 as a property.
        for threshold in -50..=0 {
            for mode in [Mode::Coarse, Mode::Fine] {
                for start in [-5, -15, -29] {
                    let mut sim = Sim::new(threshold);
                    let mut p = params(3);
                    p.mode = mode;
                    p.held_now = start;
                    let _ = search_core(&mut sim, 0, &p);
                    let mut worst: Option<i32> = None;
                    for m in &sim.tested {
                        if let Some(w) = worst {
                            assert!(
                                *m > w,
                                "threshold {threshold}: {m} offered after a failure at {w}: {:?}",
                                sim.tested
                            );
                        }
                        if *m < threshold {
                            worst = Some(worst.map_or(*m, |w| w.max(*m)));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_test_that_did_not_run_changes_nothing_and_three_in_a_row_give_up() {
        let mut sim = Sim::new(-26);
        sim.inconclusive_for = 3;
        let r = search_core(&mut sim, 0, &params(3));
        assert_eq!(r, Search::Unfinished(Why::TestsDidNotRun));
        assert!(sim.knowledge.is_empty());
        // Two that did not run, then it goes on from the same value.
        let mut sim = Sim::new(-26);
        sim.inconclusive_for = 2;
        let r = search_core(&mut sim, 0, &params(3));
        assert!(matches!(r, Search::Locked(_)));
        assert_eq!(sim.tested[0], -15);
    }

    #[test]
    fn a_cancelled_search_ends_without_a_guess() {
        let mut sim = Sim::new(-100);
        sim.cancel_after = Some(2);
        let r = search_core(&mut sim, 0, &params(3));
        assert_eq!(r, Search::Unfinished(Why::Cancelled));
    }

    #[test]
    fn a_depth_the_processor_does_not_keep_becomes_the_limit() {
        // The family starts out allowed -50, but this board stops at -40.
        let mut sim = Sim::new(-100);
        sim.keeps_to = -40;
        let mut p = params(3);
        p.model_limit = -50;
        p.deepest = -50;
        p.held_before = vec![-10];
        let r = search_core(&mut sim, 0, &p);
        let deepest_tested = *sim.tested.iter().min().unwrap();
        assert_eq!(deepest_tested, -40, "{:?}", sim.tested);
        assert_eq!(r, Search::Locked(-37));
        assert!(sim
            .said
            .iter()
            .any(|s| s.contains("the processor keeps -40")));
    }

    /// The whole of Auto on simulated cores, with the same code the window and `pbo auto` run (`recommend` and
    /// `campaign::Auto`), to the verdict "done". An earlier version asked `recommend` alone, and
    /// missed that `decide` ended the campaign before its last step.
    struct Campaign {
        limit: i32,
        step: i32,
        start: i32,
        /// What each core really holds in a short test, and in the proof at the end (never deeper).
        short: i32,
        proof: i32,
        /// How deep the board lets a value go.
        keeps_to: i32,
        /// Every failure below 0 takes the machine down: the values are gone, what was learned is there.
        crashes: bool,
    }

    impl Campaign {
        /// Plays it. Returns what the cores hold at the end, how many steps it took and how it ended.
        fn play(&self) -> (Vec<i32>, u32, crate::campaign::Verdict, Knowledge) {
            use crate::campaign::{self, Stage, Verdict};
            use crate::tuner::Headroom;
            let headroom = Headroom::new(3, [0]);
            // Core 0 is preferred, core 1 is not; they are otherwise the same.
            let mut sims = [Sim::new(self.short), Sim::new(self.short)];
            for sim in &mut sims {
                sim.keeps_to = self.keeps_to;
            }
            let mut held: BTreeMap<u32, i32> = BTreeMap::from([(0, self.start), (1, self.start)]);
            let mut auto = campaign::Auto::default();
            let mut steps = 0;
            loop {
                let mut k = Knowledge::new();
                for (c, sim) in sims.iter().enumerate() {
                    if let Some(v) = sim.knowledge.get(&(c as u32)) {
                        k.insert(c as u32, *v);
                    }
                }
                let next = campaign::recommend(
                    &[0, 1],
                    &held,
                    &k,
                    self.limit,
                    true,
                    true,
                    &headroom,
                    self.step,
                );
                let verdict = auto.next(&next, &held);
                if verdict != Verdict::Run {
                    return (held.values().copied().collect(), steps, verdict, k);
                }
                steps += 1;
                assert!(steps < 100, "never ends: {held:?} {k:?}");
                let mut clean = true;
                let mut crashed = false;
                if next.use_auto_tuner {
                    for core in next.cores.clone() {
                        let mut p = params(headroom.of(core));
                        p.model_limit = self.limit;
                        p.deepest = self.limit;
                        p.mode = Mode::Steps(self.step);
                        p.held_now = held[&core];
                        let sim = &mut sims[core as usize];
                        sim.stop_at_a_failure = self.crashes;
                        match search_core(sim, core as usize, &p) {
                            Search::Locked(v) => {
                                held.insert(core, v);
                            }
                            Search::Unfinished(Why::Cancelled) => {
                                crashed = true;
                                break;
                            }
                            other => panic!("core {core}: {other:?}"),
                        }
                    }
                } else {
                    let holds = if next.stage == Stage::Confirm {
                        self.proof
                    } else {
                        self.short
                    };
                    for (c, sim) in sims.iter_mut().enumerate() {
                        let margin = held[&(c as u32)];
                        let result = if margin >= holds {
                            TestResult::Pass
                        } else {
                            TestResult::Fail
                        };
                        clean &= result == TestResult::Pass;
                        sim.record(c, margin, result);
                    }
                }
                if crashed {
                    // The machine starts again with the values of the BIOS, the proven ones are put back, and Auto is carried on
                    // by a process that knows nothing but what is on record.
                    for (core, value) in held.iter_mut() {
                        sims[*core as usize].down = false;
                        let known = sims[*core as usize].knowledge(*core as usize);
                        *value = campaign::proven_value(&known, self.limit, headroom.of(*core))
                            .unwrap_or(self.start);
                        assert!(!known.is_known_bad(*value), "put back to a bad value");
                        assert!(
                            known.best_passed.is_none_or(|best| *value >= best),
                            "put back deeper than anything that held"
                        );
                    }
                    auto = campaign::Auto::default();
                } else {
                    auto.ended(clean);
                }
            }
        }
    }

    #[test]
    fn auto_always_gets_to_the_end_of_its_proof() {
        use crate::campaign::Verdict;
        let mut played = 0;
        for limit in [-30, -50] {
            for short in limit - 2..=0 {
                for step in 1..=6 {
                    for start in [0, -10, -20, limit] {
                        // The proof finds what the short test missed, by this much.
                        for stricter in [0, 2, 5] {
                            for keeps_to in [limit, limit + 8] {
                                for crashes in [false, true] {
                                    let c = Campaign {
                                        limit,
                                        step,
                                        start: start.max(keeps_to),
                                        short,
                                        proof: (short + stricter).min(0),
                                        keeps_to,
                                        crashes,
                                    };
                                    let case = format!(
                                        "limit {limit}, holds {short}, proof {}, step {step}, start {start}, keeps {keeps_to}, crashes {crashes}",
                                        c.proof
                                    );
                                    let (held, steps, verdict, k) = c.play();
                                    assert_eq!(
                                        verdict,
                                        Verdict::Done,
                                        "{case}: after {steps} steps {held:?} {k:?}"
                                    );
                                    // Done means that what the cores hold really holds.
                                    assert!(held.iter().all(|v| *v >= c.proof), "{case}: {held:?}");
                                    // And not given away: no shallower than the headroom (5 for the preferred core) and the
                                    // steps explain. Only where no proof or crash had a say.
                                    if stricter == 0 && !crashes {
                                        let edge = short.max(keeps_to);
                                        assert!(
                                            held[0] <= (edge + 5 + 2 * step).min(0)
                                                && held[1] <= (edge + 3 + 2 * step).min(0),
                                            "{case}: {held:?}"
                                        );
                                        assert!(steps <= 5, "{case}: {steps} steps");
                                    }
                                    played += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(played > 20_000, "{played}");
    }

    #[test]
    fn a_closed_run_gives_each_core_its_own_value_back_and_a_crash_only_what_is_proven() {
        use crate::campaign::value_to_put_back;
        let known = |best, worst| CoreKnowledge {
            best_passed: best,
            worst_failed: worst,
        };
        // Parked at 0 when the window was closed; nothing is known about this core, and still it had a value.
        assert_eq!(value_to_put_back(None, Some(-25), false, -30, 3), Some(-25));
        // Its own value is one it fails at by now: what is proven instead.
        let k = known(Some(-20), Some(-25));
        assert_eq!(
            value_to_put_back(Some(&k), Some(-25), false, -30, 3),
            Some(-17)
        );
        // After a crash a value that only happened to be there is not written.
        assert_eq!(value_to_put_back(None, Some(-25), true, -30, 3), None);
        let k = known(Some(-20), None);
        assert_eq!(
            value_to_put_back(Some(&k), Some(-25), true, -30, 3),
            Some(-17)
        );
    }

    #[test]
    fn a_proof_that_goes_on_ends_only_when_a_core_fails_and_starts_to_count_anew() {
        use crate::campaign::{recommend, Auto, Stage, Verdict};
        let headroom = crate::tuner::Headroom::new(3, []);
        let known = |best, worst| {
            Knowledge::from([(
                0,
                CoreKnowledge {
                    best_passed: Some(best),
                    worst_failed: worst,
                },
            )])
        };
        let mut held = BTreeMap::from([(0, -27)]);
        let mut auto = Auto::keep_proving();
        let ask = |auto: &mut Auto, held: &BTreeMap<u32, i32>, k: &Knowledge| {
            let next = recommend(&[0], held, k, -30, true, true, &headroom, 5);
            (auto.next(&next, held), next.stage)
        };
        for round in 0..40 {
            assert_eq!(auto.proven_rounds(), round);
            let now = ask(&mut auto, &held, &known(-30, None));
            assert_eq!(now, (Verdict::Run, Stage::Confirm), "round {round}");
            auto.ended(true);
        }
        // Round 41 finds an error: back to the search, and the rounds that were passed were for another value.
        ask(&mut auto, &held, &known(-30, None));
        auto.ended(false);
        assert_eq!(auto.proven_rounds(), 0);
        let k = Knowledge::from([(
            0,
            CoreKnowledge {
                best_passed: None,
                worst_failed: Some(-27),
            },
        )]);
        assert_eq!(ask(&mut auto, &held, &k), (Verdict::Run, Stage::Narrow));
        held.insert(0, -19);
        auto.ended(true);
        let now = ask(&mut auto, &held, &known(-22, Some(-27)));
        assert_eq!(now, (Verdict::Run, Stage::Confirm));
        // Without the wish to go on, the first proof that passes is the end.
        let mut once = Auto::default();
        assert_eq!(
            ask(&mut once, &held, &known(-22, Some(-27))).0,
            Verdict::Run
        );
        once.ended(true);
        assert_eq!(
            ask(&mut once, &held, &known(-22, Some(-27))).0,
            Verdict::Done
        );
    }

    #[test]
    fn a_core_that_fails_without_any_undervolt_ends_the_search_at_zero() {
        // Not the curve's fault (memory, cooling): the search has to end, not fall over.
        let mut sim = Sim::new(1);
        sim.knowledge.insert(
            0,
            CoreKnowledge {
                best_passed: None,
                worst_failed: Some(0),
            },
        );
        let mut p = params(3);
        p.held_now = 0;
        assert_eq!(search_core(&mut sim, 0, &p), Search::Locked(0));
    }

    #[test]
    fn the_start_that_was_chosen_is_where_a_core_begins_that_has_only_held_at_zero() {
        // The first step of Auto tests a core at the 0 it holds, and that it passes there is no undervolt.
        let mut sim = Sim::new(-24);
        knowledge::record_pass(&mut sim.knowledge, 0, 0);
        let mut p = params(3);
        p.mode = Mode::Steps(5);
        p.held_now = 0;
        p.suggested_start = -20;
        assert_eq!(search_core(&mut sim, 0, &p), Search::Locked(-17));
        assert_eq!(sim.tested, vec![-20, -25]);
    }

    #[test]
    fn a_search_that_went_down_with_the_machine_goes_on_a_whole_step_above_the_failure() {
        let mut sim = Sim::new(-12);
        knowledge::record_pass(&mut sim.knowledge, 0, 0);
        knowledge::record_failure(&mut sim.knowledge, 0, -20);
        let mut p = params(3);
        p.mode = Mode::Steps(5);
        p.held_now = 0;
        p.suggested_start = -20;
        assert_eq!(search_core(&mut sim, 0, &p), Search::Locked(-7));
        assert_eq!(sim.tested, vec![-15, -10]);
    }

    #[test]
    fn writes_that_do_not_work_end_the_search_without_a_result() {
        // Whatever is asked for, the core stays at 0: nothing is tested and nothing is remembered.
        let mut sim = Sim::new(-100);
        sim.keeps_to = 0;
        assert_eq!(
            search_core(&mut sim, 0, &params(3)),
            Search::Unfinished(Why::CannotSet)
        );
        assert!(sim.tested.is_empty() && sim.knowledge.is_empty());
    }
}
