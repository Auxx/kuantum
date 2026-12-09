//! The changes for each output: one in flight at a time, the rest waiting
//! in order, except that a newer brightness change replaces one still
//! waiting, so dragging a slider doesn't flood the compositor. Each change
//! carries the waiters (`W`) to tell once it is applied; a replaced
//! change's waiters move to its replacement.

use std::collections::{HashMap, VecDeque};

use super::OutputChange;

pub struct Queue<W> {
    outputs: HashMap<String, VecDeque<(OutputChange, Vec<W>)>>,
    /// The waiters of each output's change in flight.
    in_flight: HashMap<String, Vec<W>>,
}

impl<W> Default for Queue<W> {
    fn default() -> Self {
        Queue { outputs: HashMap::new(), in_flight: HashMap::new() }
    }
}

impl<W> Queue<W> {
    /// Adds a change to the output's queue; a brightness change replaces
    /// one still waiting and goes last.
    pub fn push(&mut self, output: &str, change: OutputChange, waiter: W) {
        let waiting = self.outputs.entry(output.to_owned()).or_default();
        let mut waiters = Vec::new();
        if let OutputChange::Brightness(_) = change
            && let Some(index) = waiting.iter().position(|(c, _)| matches!(c, OutputChange::Brightness(_)))
            && let Some((_, replaced)) = waiting.remove(index)
        {
            waiters = replaced;
        }
        waiters.push(waiter);
        waiting.push_back((change, waiters));
    }

    /// The output's next change, now in flight; `None` when one already is
    /// or nothing waits.
    pub fn start(&mut self, output: &str) -> Option<OutputChange> {
        if self.in_flight.contains_key(output) {
            return None;
        }
        let waiting = self.outputs.get_mut(output)?;
        let next = waiting.pop_front();
        if waiting.is_empty() {
            self.outputs.remove(output);
        }
        let (change, waiters) = next?;
        self.in_flight.insert(output.to_owned(), waiters);
        Some(change)
    }

    /// The output's change in flight is done (applied, failed or refused
    /// before reaching Plasma): returns its waiters and frees the output.
    pub fn finish(&mut self, output: &str) -> Vec<W> {
        self.in_flight.remove(output).unwrap_or_default()
    }

    /// Empties every queue, the changes in flight included, returning
    /// every waiter.
    pub fn drain(&mut self) -> Vec<W> {
        let waiting = self.outputs.drain().flat_map(|(_, waiting)| waiting).flat_map(|(_, waiters)| waiters);
        let in_flight = self.in_flight.drain().flat_map(|(_, waiters)| waiters);
        waiting.chain(in_flight).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every change of the output, each applied in turn, with its waiters.
    fn changes(queue: &mut Queue<u32>, output: &str) -> Vec<(OutputChange, Vec<u32>)> {
        std::iter::from_fn(|| queue.start(output).map(|change| (change, queue.finish(output)))).collect()
    }

    #[test]
    fn newer_brightness_replaces_waiting() {
        let mut queue = Queue::default();
        queue.push("DP-2", OutputChange::Brightness(10), 1);
        queue.push("DP-2", OutputChange::Brightness(20), 2);
        queue.push("DP-2", OutputChange::Brightness(30), 3);
        assert_eq!(changes(&mut queue, "DP-2"), [(OutputChange::Brightness(30), vec![1, 2, 3])]);
    }

    #[test]
    fn replacing_brightness_goes_last() {
        let mut queue = Queue::default();
        queue.push("DP-2", OutputChange::Brightness(10), 1);
        queue.push("DP-2", OutputChange::Hdr(false), 2);
        queue.push("DP-2", OutputChange::Brightness(30), 3);
        assert_eq!(
            changes(&mut queue, "DP-2"),
            [(OutputChange::Hdr(false), vec![2]), (OutputChange::Brightness(30), vec![1, 3])]
        );
    }

    #[test]
    fn other_changes_keep_order() {
        let mut queue = Queue::default();
        queue.push("DP-2", OutputChange::Hdr(true), 1);
        queue.push("DP-2", OutputChange::SdrBrightness(250), 2);
        queue.push("DP-2", OutputChange::SdrBrightness(300), 3);
        queue.push("DP-2", OutputChange::Hdr(false), 4);
        assert_eq!(
            changes(&mut queue, "DP-2"),
            [
                (OutputChange::Hdr(true), vec![1]),
                (OutputChange::SdrBrightness(250), vec![2]),
                (OutputChange::SdrBrightness(300), vec![3]),
                (OutputChange::Hdr(false), vec![4]),
            ]
        );
    }

    #[test]
    fn outputs_are_independent() {
        let mut queue = Queue::default();
        queue.push("DP-2", OutputChange::Brightness(10), 1);
        queue.push("DP-3", OutputChange::Brightness(20), 2);
        assert_eq!(changes(&mut queue, "DP-3"), [(OutputChange::Brightness(20), vec![2])]);
        assert_eq!(changes(&mut queue, "DP-2"), [(OutputChange::Brightness(10), vec![1])]);
    }

    #[test]
    fn one_change_in_flight_per_output() {
        let mut queue = Queue::default();
        queue.push("DP-2", OutputChange::Hdr(true), 1);
        queue.push("DP-2", OutputChange::Hdr(false), 2);
        queue.push("DP-3", OutputChange::Hdr(true), 3);
        assert_eq!(queue.start("DP-2"), Some(OutputChange::Hdr(true)));
        assert_eq!(queue.start("DP-2"), None, "DP-2 is busy");
        assert_eq!(queue.start("DP-3"), Some(OutputChange::Hdr(true)), "DP-3 is not");
    }

    #[test]
    fn finish_returns_waiters_and_frees_output() {
        let mut queue = Queue::default();
        queue.push("DP-2", OutputChange::Brightness(10), 1);
        assert_eq!(queue.start("DP-2"), Some(OutputChange::Brightness(10)));
        // Waits behind the change in flight, and doesn't replace it.
        queue.push("DP-2", OutputChange::Brightness(20), 2);
        queue.push("DP-2", OutputChange::Brightness(30), 3);
        assert_eq!(queue.finish("DP-2"), [1]);
        assert_eq!(queue.start("DP-2"), Some(OutputChange::Brightness(30)));
        assert_eq!(queue.finish("DP-2"), [2, 3]);
        assert_eq!(queue.start("DP-2"), None, "nothing left");
        assert_eq!(queue.finish("DP-2"), Vec::<u32>::new());
    }

    #[test]
    fn drain_includes_in_flight() {
        let mut queue = Queue::default();
        queue.push("DP-2", OutputChange::Hdr(true), 1);
        queue.push("DP-2", OutputChange::Hdr(false), 2);
        queue.start("DP-2");
        let mut waiters = queue.drain();
        waiters.sort();
        assert_eq!(waiters, [1, 2]);
        queue.push("DP-2", OutputChange::Hdr(true), 3);
        assert_eq!(queue.start("DP-2"), Some(OutputChange::Hdr(true)), "not busy after drain");
    }

    #[test]
    fn drain_takes_every_waiter() {
        let mut queue = Queue::default();
        queue.push("DP-2", OutputChange::Brightness(10), 1);
        queue.push("DP-2", OutputChange::Brightness(20), 2);
        queue.push("DP-3", OutputChange::Hdr(true), 3);
        let mut waiters = queue.drain();
        waiters.sort();
        assert_eq!(waiters, [1, 2, 3]);
        assert_eq!(queue.start("DP-2"), None);
    }
}
