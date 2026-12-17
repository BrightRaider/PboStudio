//! Crashes in daily use (ADR-0018): a value can hold for hours under a test and go down in a game. Windows then logs a fatal machine
//! check that names the cores, and that is as good a finding as any of our own. It is offered to the person, with the value each
//! core held at that moment, and noted when they say so: nothing here writes into the memory by itself.
//!
//! What a core held when it crashed cannot be read afterwards, so the values are kept whenever they change (`values_history.json`).

use serde_json::{json, Value};

use crate::eventlog::{self, Names};
use crate::store::{self, Store};
use pbo_core::whea::{self, WheaEvent};

const HISTORY: &str = "values_history.json";
const SEEN: &str = "whea_seen.json";
/// How many changes of the values are kept.
const KEPT: usize = 400;
/// Without a mark of what was seen, how far back a crash is still news.
const NEWS_DAYS: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crash {
    /// UTC, as Windows writes it.
    pub time: String,
    /// The cores it names, each with the value it held then.
    pub cores: Vec<(usize, i32)>,
    /// Whether the values are those of that moment, or only those of now because nothing was kept yet.
    pub values_known: bool,
}

fn read_history(store: &Store) -> Vec<(i64, Vec<i32>)> {
    let Ok(text) = std::fs::read_to_string(store.root.join(HISTORY)) else {
        return Vec::new();
    };
    let doc: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    doc.as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let values = e["values"]
                .as_array()?
                .iter()
                .filter_map(|v| v.as_i64().map(|v| v as i32))
                .collect();
            Some((e["since"].as_i64()?, values))
        })
        .collect()
}

/// Keeps the values the cores hold now, if they are not the last ones kept. Not called under a run: test values are the run's own.
pub fn keep_values(store: &Store, values: &[i32]) {
    if values.is_empty() {
        return;
    }
    let mut history = read_history(store);
    // The same values again, seen since this start of Windows: nothing new. After a restart they are written down again, because a
    // restart takes live values away and only this says that they are there once more.
    let started = store::now_unix() - (pbo_os::uptime_ms() / 1000) as i64;
    if history
        .last()
        .is_some_and(|(since, v)| v == values && *since >= started)
    {
        return;
    }
    history.push((store::now_unix(), values.to_vec()));
    let from = history.len().saturating_sub(KEPT);
    let list: Vec<Value> = history[from..]
        .iter()
        .map(|(since, values)| json!({ "since": since, "values": values }))
        .collect();
    let text = serde_json::to_string(&list).unwrap_or_default();
    let _ = store::atomic_write(&store.root.join(HISTORY), text.as_bytes());
}

/// The newest crash among `fatal` that is news: after `since`, and naming a core that held an undervolt.
fn newest(
    fatal: &[WheaEvent],
    since: &str,
    history: &[(i64, Vec<i32>)],
    now: &[i32],
    starts: &[i64],
    core_of: &dyn Fn(&WheaEvent) -> Option<usize>,
) -> Option<Crash> {
    let news: Vec<WheaEvent> = fatal
        .iter()
        .filter(|e| e.time.as_str() > since)
        .cloned()
        .collect();
    whea::crashes(&news, 120)
        .into_iter()
        .rev()
        .find_map(|crash| {
            let time = crash.last()?.time.clone();
            let at = whea::epoch_seconds(&time)?;
            // What was held before Windows last started says nothing: live values do not survive that.
            let then = history
                .iter()
                .rev()
                .find(|(since, _)| *since <= at)
                .filter(|(since, _)| !starts.iter().any(|s| since < s && *s <= at));
            let values = then.map_or(now, |(_, v)| v.as_slice());
            let mut cores: Vec<(usize, i32)> = crash
                .iter()
                .filter_map(core_of)
                .filter_map(|c| Some((c, *values.get(c)?)))
                .filter(|(_, value)| *value < 0)
                .collect();
            cores.sort_unstable();
            cores.dedup();
            (!cores.is_empty()).then_some(Crash {
                time,
                cores,
                values_known: then.is_some(),
            })
        })
}

/// A crash Windows has logged since the last one that was dealt with. Asks the event log, so it takes a moment.
pub fn crash(store: &Store, now: &[i32]) -> Option<Crash> {
    let seen = std::fs::read_to_string(store.root.join(SEEN))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["LastSeen"].as_str().map(str::to_string))
        .unwrap_or_else(|| whea::iso_from_epoch(store::now_unix() - NEWS_DAYS * 86_400));
    let names = Names::measure();
    newest(
        &eventlog::fatal(50),
        &seen,
        &read_history(store),
        now,
        &eventlog::starts(&seen),
        &|e| names.core_of(e),
    )
}

/// Everything up to `time` has been dealt with, one way or the other.
pub fn dealt_with(store: &Store, time: &str) {
    let text = json!({ "LastSeen": time }).to_string();
    let _ = store::atomic_write(&store.root.join(SEEN), text.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fatal(time: &str, apic: u32) -> WheaEvent {
        WheaEvent {
            id: whea::EVENT_FATAL,
            time: time.into(),
            warning: false,
            apic_id: Some(apic),
        }
    }

    fn core_of(e: &WheaEvent) -> Option<usize> {
        e.apic_id.map(|a| a as usize / 2)
    }

    const DAY: &str = "2026-12-04T14:14:30.0Z";

    #[test]
    fn a_crash_in_a_game_is_offered_with_the_values_of_that_moment() {
        let at = whea::epoch_seconds(DAY).unwrap();
        let events = [fatal(DAY, 9), fatal(DAY, 0)];
        // Since then the values were made milder: what counts is what was held when it went down.
        let history = [
            (at - 900, vec![-20, 0, 0, 0, -28]),
            (at + 900, vec![-19, 0, 0, 0, -27]),
        ];
        let found = newest(
            &events,
            "2026-12-01",
            &history,
            &[-19, 0, 0, 0, -27],
            &[],
            &core_of,
        );
        assert_eq!(
            found,
            Some(Crash {
                time: DAY.into(),
                cores: vec![(0, -20), (4, -28)],
                values_known: true
            })
        );
        // Nothing kept from before: the values of now, and it says that they are.
        let found = newest(
            &events,
            "2026-12-01",
            &history[1..],
            &[-19, 0, 0, 0, -27],
            &[],
            &core_of,
        )
        .unwrap();
        assert_eq!(
            (found.cores, found.values_known),
            (vec![(0, -19), (4, -27)], false)
        );
        // Windows was started in between: what was set live before that was gone.
        let found = newest(
            &events,
            "2026-12-01",
            &history,
            &[0, 0, 0, 0, -27],
            &[at - 60],
            &core_of,
        )
        .unwrap();
        assert_eq!((found.cores, found.values_known), (vec![(4, -27)], false));
    }

    #[test]
    fn what_was_dealt_with_and_a_core_without_an_undervolt_are_no_news() {
        let events = [fatal(DAY, 9)];
        assert_eq!(
            newest(&events, DAY, &[], &[-20, 0, 0, 0, -28], &[], &core_of),
            None
        );
        assert_eq!(
            newest(
                &events,
                "2026-12-01",
                &[],
                &[-20, 0, 0, 0, 0],
                &[],
                &core_of
            ),
            None
        );
        assert_eq!(newest(&[], "2026-12-01", &[], &[-20], &[], &core_of), None);
    }

    /// What this machine really logged, for looking at; reads the event log and writes nothing.
    #[test]
    #[ignore]
    fn the_crash_this_machine_logged() {
        let store = Store {
            root: std::env::temp_dir().join("pbo-daily-nothing-kept"),
        };
        println!(
            "{:?}",
            crash(&store, &[-19, -25, -30, -30, -27, -30, -30, -30])
        );
    }

    #[test]
    fn values_are_kept_when_they_change_and_the_mark_is_found_again() {
        let root = std::env::temp_dir().join(format!("pbo-daily-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let s = Store { root };
        for v in [[-20, -25], [-20, -25], [-19, -25]] {
            keep_values(&s, &v);
        }
        let h = read_history(&s);
        assert_eq!(
            h.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(),
            [[-20, -25], [-19, -25]]
        );
        dealt_with(&s, DAY);
        assert!(std::fs::read_to_string(s.root.join(SEEN))
            .unwrap()
            .contains(DAY));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
