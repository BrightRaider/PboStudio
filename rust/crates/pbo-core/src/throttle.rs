//! Whether the processor is at its own temperature limit, and what that costs (ADR-0007, point 6).
//!
//! That is no reason to stop: the processor is made to run there and looks after itself. But it lowers its clock to do so. The
//! person can do something about that and get more performance, so it is said, with the number. The limit is the one the processor
//! reports: a number of one's own would be wrong on the next generation, some of which run at 95 degrees by design.

/// How long it has to sit there without a break before it is worth a word, in seconds. A peak at the start of a load is ordinary.
pub const SECONDS_AT_LIMIT: f64 = 30.0;
/// How close to the limit counts as at it, in degrees: a processor that regulates hovers just below.
pub const MARGIN: f32 = 1.0;
/// A smaller difference than this, in MHz, is the ordinary up and down of a clock.
pub const NOTICEABLE_MHZ: f32 = 25.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Notice {
    pub temperature: f32,
    pub limit: f32,
    /// How much lower the core ran at the limit than before it got there, in MHz; 0 when there is no difference to speak of, and
    /// none when it was at the limit from the beginning or the clock cannot be read.
    pub lost_mhz: Option<u32>,
}

/// Watches one test of one core.
#[derive(Debug, Clone, Copy, Default)]
pub struct Watch {
    since: Option<f64>,
    /// The highest clock of the core while the processor was below its limit.
    free: Option<f32>,
    /// The clocks while it was at the limit: their sum and how many.
    held_back: (f32, u32),
    said: bool,
}

impl Watch {
    /// One reading at `now` (seconds on any steady clock): the temperature, the processor's limit and the clock of the core under
    /// test. Gives a notice once, when the processor has been at its limit for long enough. A reading that is missing neither
    /// clears nor accuses.
    pub fn feed(
        &mut self,
        now: f64,
        temperature: Option<f32>,
        limit: Option<f32>,
        clock_mhz: Option<f32>,
    ) -> Option<Notice> {
        let (temperature, limit) = (temperature?, limit?);
        if temperature < limit - MARGIN {
            self.since = None;
            self.held_back = (0.0, 0);
            if let Some(clock) = clock_mhz {
                self.free = Some(self.free.map_or(clock, |f| f.max(clock)));
            }
            return None;
        }
        if let Some(clock) = clock_mhz {
            self.held_back.0 += clock;
            self.held_back.1 += 1;
        }
        let since = *self.since.get_or_insert(now);
        if self.said || now - since < SECONDS_AT_LIMIT {
            return None;
        }
        self.said = true;
        let lost_mhz = match (self.free, self.held_back) {
            (Some(free), (sum, n)) if n > 0 => {
                let lost = free - sum / n as f32;
                Some(if lost >= NOTICEABLE_MHZ {
                    lost.round() as u32
                } else {
                    0
                })
            }
            _ => None,
        };
        Some(Notice {
            temperature,
            limit,
            lost_mhz,
        })
    }
}

const WORDS: &str = "the processor is at its temperature limit";

/// The line for the log. [`read_line`] understands it again: the window learns what happened from the lines of a run, also from a
/// run that a helper does.
pub fn line(core: usize, n: &Notice) -> String {
    let clock = match n.lost_mhz {
        Some(0) => "its clock has not dropped noticeably".to_string(),
        Some(mhz) => format!("has lowered its clock by about {mhz} MHz"),
        None => "has lowered its clock".to_string(),
    };
    format!(
        "core {core:2}: {WORDS} ({:.0} of {:.0} °C), and {clock}. The test goes on.",
        n.temperature, n.limit
    )
}

/// The core and the clock it lost, from a line [`line`] wrote.
pub fn read_line(text: &str) -> Option<(usize, Option<u32>)> {
    let (head, rest) = text.split_once(WORDS)?;
    let core = head
        .rsplit_once("core")?
        .1
        .trim()
        .trim_end_matches(':')
        .parse()
        .ok()?;
    let lost = if rest.contains("not dropped") {
        Some(0)
    } else {
        rest.split_once("by about ")
            .and_then(|(_, r)| r.split_once(" MHz"))
            .and_then(|(n, _)| n.parse().ok())
    };
    Some((core, lost))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds one reading every five seconds and gives the notice with the second it came at.
    fn run(readings: &[(Option<f32>, f32)], limit: Option<f32>) -> Option<(usize, Notice)> {
        let mut watch = Watch::default();
        let mut found = None;
        for (i, (temperature, clock)) in readings.iter().enumerate() {
            if let Some(n) = watch.feed(i as f64 * 5.0, *temperature, limit, Some(*clock)) {
                assert!(found.is_none(), "said twice");
                found = Some((i * 5, n));
            }
        }
        found
    }

    fn hot(n: usize, clock: f32) -> Vec<(Option<f32>, f32)> {
        vec![(Some(89.6), clock); n]
    }

    #[test]
    fn half_a_minute_at_the_limit_is_said_once_with_the_clock_it_costs() {
        let mut readings = vec![(Some(70.0), 4300.0), (Some(82.0), 4450.0)];
        readings.extend(hot(30, 4200.0));
        let (second, n) = run(&readings, Some(90.0)).unwrap();
        assert_eq!((second, n.lost_mhz), (40, Some(250)));
    }

    #[test]
    fn a_clock_that_stays_up_lost_nothing_and_one_never_seen_free_is_not_guessed() {
        let mut readings = vec![(Some(80.0), 4450.0)];
        readings.extend(hot(10, 4440.0));
        assert_eq!(run(&readings, Some(90.0)).unwrap().1.lost_mhz, Some(0));
        assert_eq!(run(&hot(10, 4200.0), Some(90.0)).unwrap().1.lost_mhz, None);
    }

    #[test]
    fn a_peak_and_a_warm_processor_are_not_worth_a_word() {
        let mut readings = hot(6, 4200.0);
        readings.push((Some(84.0), 4300.0));
        readings.extend(hot(6, 4200.0));
        assert_eq!(run(&readings, Some(90.0)), None);
        assert_eq!(run(&[(Some(88.0), 4200.0); 50], Some(90.0)), None);
        // 90 degrees is an ordinary day for a processor whose limit is 95.
        assert_eq!(run(&hot(50, 4200.0), Some(95.0)), None);
    }

    #[test]
    fn what_cannot_be_read_is_not_guessed() {
        assert_eq!(run(&hot(50, 4200.0), None), None);
        assert_eq!(run(&[(None, 4200.0); 50], Some(90.0)), None);
        // A gap in the readings does not start the clock again.
        let mut readings = hot(3, 4200.0);
        readings.push((None, 4200.0));
        readings.extend(hot(6, 4200.0));
        assert_eq!(run(&readings, Some(90.0)).unwrap().0, 30);
    }

    #[test]
    fn the_line_is_understood_again() {
        for lost_mhz in [None, Some(0), Some(250)] {
            let n = Notice {
                temperature: 89.8,
                limit: 90.0,
                lost_mhz,
            };
            let text = line(3, &n);
            assert_eq!(read_line(&text), Some((3, lost_mhz)), "{text}");
            assert_eq!(
                read_line(&format!("12:00:00 [1] {}", line(11, &n))),
                Some((11, lost_mhz))
            );
        }
        assert_eq!(read_line("core  3: held at -20 (0 full sweeps)"), None);
    }
}
