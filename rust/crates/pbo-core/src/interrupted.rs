//! Crash or closed program (invariant I9).
//!
//! Any run that ends abnormally leaves its state file: a crash, but also a kill from the task manager, a crash of
//! this program, or a window closed mid-run. Every one used to be reported as an unexpected system restart, and the
//! margin the core held was written into the tuner's memory as a failure for good. A core that never failed was
//! capped for something it did not do. It is a crash only if the computer started again after the state was last
//! written. Vectors: `spec/vectors/interrupted-run.json`.

/// Whether the machine first went down in an orderly way after the state was written: a restart for an update or by the person,
/// with a test still going. Nothing failed then, and nothing may be held against the core. `clean` is the first orderly shutdown
/// Windows logged after that moment, `unexpected` the first "restarted without shutting down" (logged at the start that follows a
/// crash); both in the event log's own time format, which sorts as text. Only a logged orderly shutdown counts: without one it
/// was a crash, because a crash that is missed costs more than one too many.
pub fn shut_down_in_order(clean: Option<&str>, unexpected: Option<&str>) -> bool {
    match (clean, unexpected) {
        (Some(clean), Some(unexpected)) => clean < unexpected,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

/// `None` when there is no state file, so nothing was interrupted. Otherwise whether the system restarted after
/// the state was last written (`true`: a crash or a reset) or stayed up (`false`: the program was closed or
/// killed, and nothing about the core is known to have failed). Times are seconds on any common scale.
pub fn system_restarted(state_last_written: Option<i64>, system_started: i64) -> Option<bool> {
    state_last_written.map(|written| system_started > written)
}

/// What each core is to hold after a run whose program was closed: its own value where the core still holds what the run had put
/// on it, and what it holds now where that was changed since.
pub fn own_values(now: &[i32], left_by_the_run: &[i32], own: &[i32]) -> Vec<i32> {
    now.iter()
        .enumerate()
        .map(|(c, now)| match (left_by_the_run.get(c), own.get(c)) {
            (Some(left), Some(own)) if left == now => *own,
            _ => *now,
        })
        .collect()
}

/// Which values a crash is held against. `held` is what every core held at that moment and `named` the cores the fatal machine
/// checks of the crash name. The core under test is the first to suspect. But when Windows names others and not it, and one of
/// those held an undervolt, then it was that one: a core at 0 holds nothing that could have failed.
pub fn blame_for_crash(
    tested: usize,
    margin: i32,
    held: &[i32],
    named: &[usize],
) -> Vec<(usize, i32)> {
    let others: Vec<(usize, i32)> = named
        .iter()
        .filter(|c| **c != tested)
        .filter_map(|c| Some((*c, *held.get(*c)?)))
        .filter(|(_, value)| *value < 0)
        .collect();
    if named.contains(&tested) || others.is_empty() {
        vec![(tested, margin)]
    } else {
        others
    }
}

#[cfg(test)]
mod tests {
    use super::{blame_for_crash, own_values, shut_down_in_order};

    #[test]
    fn parked_cores_get_their_own_value_back_and_what_was_set_since_stays() {
        // Core 1 was under test at -28, the others parked at 0; core 2 was set to -10 by hand afterwards.
        assert_eq!(
            own_values(&[0, -28, -10], &[0, -28, 0], &[-20, -25, -30]),
            vec![-20, -25, -10]
        );
        assert_eq!(own_values(&[-5], &[], &[]), vec![-5]);
    }

    #[test]
    fn a_crash_is_held_against_the_core_windows_names() {
        let held = [-20, -25, -30, -30];
        // The core under test, also when others are named with it or nobody is.
        assert_eq!(blame_for_crash(2, -30, &held, &[2]), vec![(2, -30)]);
        assert_eq!(blame_for_crash(2, -30, &held, &[0, 2]), vec![(2, -30)]);
        assert_eq!(blame_for_crash(2, -30, &held, &[]), vec![(2, -30)]);
        // Another one that held an undervolt of its own.
        assert_eq!(blame_for_crash(2, -30, &held, &[1]), vec![(1, -25)]);
        // With the others at 0 nobody else can have been it, and neither can a core that does not exist.
        assert_eq!(
            blame_for_crash(2, -30, &[0, 0, -30, 0], &[1]),
            vec![(2, -30)]
        );
        assert_eq!(blame_for_crash(2, -30, &held, &[9]), vec![(2, -30)]);
    }

    #[test]
    fn only_a_shutdown_that_came_before_any_crash_clears_the_core() {
        let (early, late) = ("2026-12-15T16:20:12.09Z", "2026-12-15T16:26:31.83Z");
        // Windows restarted for an update with a test going.
        assert!(shut_down_in_order(Some(early), None));
        assert!(shut_down_in_order(Some(early), Some(late)));
        // It crashed, came back, and was shut down in order later.
        assert!(!shut_down_in_order(Some(late), Some(early)));
        // Nothing in order on record: a crash.
        assert!(!shut_down_in_order(None, Some(early)));
        assert!(!shut_down_in_order(None, None));
    }
}
