//! The changes waiting for each output: applied one at a time, in order,
//! except that a newer brightness change replaces one still waiting, so
//! dragging a slider doesn't flood the compositor. Each change carries the
//! waiters (`W`) to tell once it is applied; a replaced change's waiters
//! move to its replacement.

use std::collections::{HashMap, VecDeque};

use super::OutputChange;

pub struct Queue<W> {
    outputs: HashMap<String, VecDeque<(OutputChange, Vec<W>)>>,
}

impl<W> Default for Queue<W> {
    fn default() -> Self {
        Queue { outputs: HashMap::new() }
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

    /// The output's next change and its waiters.
    pub fn pop(&mut self, output: &str) -> Option<(OutputChange, Vec<W>)> {
        let waiting = self.outputs.get_mut(output)?;
        let next = waiting.pop_front();
        if waiting.is_empty() {
            self.outputs.remove(output);
        }
        next
    }

    /// Empties every queue, returning every waiter.
    pub fn drain(&mut self) -> Vec<W> {
        self.outputs.drain().flat_map(|(_, waiting)| waiting).flat_map(|(_, waiters)| waiters).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes(queue: &mut Queue<u32>, output: &str) -> Vec<(OutputChange, Vec<u32>)> {
        std::iter::from_fn(|| queue.pop(output)).collect()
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
        assert_eq!(queue.pop("DP-3"), Some((OutputChange::Brightness(20), vec![2])));
        assert_eq!(queue.pop("DP-3"), None);
        assert_eq!(queue.pop("DP-2"), Some((OutputChange::Brightness(10), vec![1])));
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
        assert_eq!(queue.pop("DP-2"), None);
    }
}
