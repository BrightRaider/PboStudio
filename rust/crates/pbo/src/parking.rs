//! The other cores at 0 while one is under test (ADR-0018).
//!
//! An error or a crash during a test is held against the core under test. That is only fair when no other core can have caused it:
//! one that idles at a value too deep for it takes the machine down just as well. So while a core is searched, the others hold
//! nothing that could fail, and get their values back afterwards, however the run ends. The proof does not do this: there, all
//! values have to hold together.

use std::sync::Mutex;

use crate::machine::Machine;

/// What the parked cores are going to get back, for whoever shows the values: the 0 is a matter of the test and not their value.
static PARKED: Mutex<Option<Vec<i32>>> = Mutex::new(None);

fn publish(values: Option<Vec<i32>>) {
    if let Ok(mut p) = PARKED.lock() {
        *p = values;
    }
}

/// The values to show, from those read from the processor: a core that is parked shows what it gets back.
pub fn shown(read: Vec<i32>) -> Vec<i32> {
    let parked = PARKED.lock().ok().and_then(|p| p.clone());
    match parked {
        Some(values) => unpark(read, &values),
        None => read,
    }
}

fn unpark(read: Vec<i32>, values: &[i32]) -> Vec<i32> {
    read.into_iter()
        .enumerate()
        .map(|(core, held)| match values.get(core) {
            Some(value) if held == 0 => *value,
            _ => held,
        })
        .collect()
}

/// Every core's value for the length of a run. Dropping it puts each core back to its own.
pub struct Parking<'m> {
    machine: &'m Machine,
    values: Vec<i32>,
    active: bool,
    /// Whether any core was ever parked, so that nothing is written at the end of a run that parked none.
    used: bool,
}

impl<'m> Parking<'m> {
    /// `held` is what each core holds now. Without `active` it only keeps the values and parks nobody.
    pub fn new(machine: &'m Machine, held: Vec<i32>, active: bool) -> Parking<'m> {
        Parking {
            machine,
            values: held,
            active,
            used: false,
        }
    }

    /// The value of a core's own, parked or not.
    pub fn value(&self, core: usize) -> Option<i32> {
        self.values.get(core).copied()
    }

    /// A core has a new value of its own.
    pub fn settle(&mut self, core: usize, value: i32) {
        if let Some(v) = self.values.get_mut(core) {
            *v = value;
        }
    }

    /// Puts every other core at 0. What `core` holds is left to the caller, who is about to set it. Returns how many cores could
    /// not be parked.
    pub fn only(&mut self, core: usize) -> usize {
        if !self.active {
            return 0;
        }
        self.used = true;
        let mut to_show = self.values.clone();
        if let Some(v) = to_show.get_mut(core) {
            *v = 0;
        }
        publish(Some(to_show));
        (0..self.values.len())
            .filter(|c| *c != core && self.values[*c] != 0)
            .filter(|c| !matches!(self.machine.set_margin(*c, 0), Ok(0)))
            .count()
    }

    /// What every core holds while `core` is tested at `margin`: what a crash in that moment is judged by.
    pub fn during(&self, core: usize, margin: i32) -> Vec<i32> {
        self.values
            .iter()
            .enumerate()
            .map(|(c, value)| match (c == core, self.active) {
                (true, _) => margin,
                (false, true) => 0,
                (false, false) => *value,
            })
            .collect()
    }
}

impl Drop for Parking<'_> {
    fn drop(&mut self) {
        if self.used {
            for (core, value) in self.values.iter().enumerate() {
                if self.machine.read_margin(core) != Ok(*value) {
                    let _ = self.machine.set_margin(core, *value);
                }
            }
        }
        publish(None);
    }
}

#[cfg(test)]
mod tests {
    use super::unpark;

    #[test]
    fn a_parked_core_shows_the_value_it_gets_back() {
        // Core 1 is under test at -15: its own entry is 0, so that what it holds now is shown, also when that is 0.
        assert_eq!(unpark(vec![0, -15, 0], &[-20, 0, -30]), vec![-20, -15, -30]);
        assert_eq!(unpark(vec![0, 0, 0], &[-20, 0, -30]), vec![-20, 0, -30]);
        assert_eq!(unpark(vec![0, -5], &[]), vec![0, -5]);
    }
}
