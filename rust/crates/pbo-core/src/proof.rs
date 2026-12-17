//! The loads of Auto's last step, the proof (ADR-0018).
//!
//! A test of a few minutes gets through a few FFT sizes out of a hundred, and the same few every time. So the loads are spread:
//! each kind of load takes another part of the range, and every further round of the proof takes the next part, with both kinds
//! of y-cruncher in turn. Going on long enough sees all of it. And one load is the rhythm of a game: cores have held for hours
//! under a steady load and gone down in play, where a light load keeps them at their highest clock and jumps out of idle.

use crate::engine::{FftPreset, Prime95Mode};
use crate::profiles::Engine;

/// The parts the FFT range is cut into, in K. Each is a range of its own in what it loads: the caches, the memory controller, and
/// the large sizes that keep the clock highest.
pub const PARTS: [(u32, u32); 6] = [
    (8960, 32768),
    (36, 248),
    (4, 21),
    (426, 1344),
    (1344, 4096),
    (4096, 8192),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Load {
    pub engine: Engine,
    pub mode: Prime95Mode,
    pub fft: FftPreset,
    /// y-cruncher's plain program: little heat, the highest clock. Otherwise the one made for the processor.
    pub light: bool,
    /// In the rhythm of a game instead of with a pause now and then.
    pub game: bool,
}

/// How many loads one round has.
pub const LOADS: u32 = 5;

/// The loads of round `round`, counted from 0.
pub fn loads(round: u32) -> Vec<Load> {
    let part = |shift: u32| {
        let (low, high) = PARTS[((round + shift) % PARTS.len() as u32) as usize];
        FftPreset::Custom(low, high)
    };
    let prime95 = |mode, fft, game| Load {
        engine: Engine::Prime95,
        mode,
        fft,
        light: false,
        game,
    };
    vec![
        prime95(Prime95Mode::Sse, part(0), false),
        prime95(Prime95Mode::Avx, part(1), false),
        prime95(Prime95Mode::Avx2, part(2), false),
        Load {
            engine: Engine::YCruncher,
            mode: Prime95Mode::Avx2,
            fft: FftPreset::Smallest,
            light: round % 2 == 1,
            game: false,
        },
        prime95(Prime95Mode::Sse, FftPreset::Smallest, true),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn six_rounds_see_every_part_with_every_instruction_set() {
        for mode in [Prime95Mode::Sse, Prime95Mode::Avx, Prime95Mode::Avx2] {
            let seen: BTreeSet<(u32, u32)> = (0..PARTS.len() as u32)
                .flat_map(loads)
                .filter(|l| l.engine == Engine::Prime95 && l.mode == mode && !l.game)
                .map(|l| l.fft.range())
                .collect();
            assert_eq!(seen.len(), PARTS.len(), "{mode:?}");
        }
    }

    #[test]
    fn every_round_has_all_kinds_of_load_and_the_light_program_comes_in_turn() {
        for round in 0..20 {
            let l = loads(round);
            assert_eq!(l.len() as u32, LOADS);
            assert_eq!(l.iter().filter(|l| l.game).count(), 1);
            // Three different parts in one round.
            let parts: BTreeSet<_> = l[..3].iter().map(|l| l.fft.range()).collect();
            assert_eq!(parts.len(), 3);
            assert_eq!(l[3].light, round % 2 == 1);
            assert!(l
                .iter()
                .all(|l| l.fft.range().0 >= 4 && l.fft.range().0 < l.fft.range().1));
        }
    }
}
