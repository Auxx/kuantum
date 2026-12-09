//! A stand-in for Plasma in tests: the screens are whatever the test sets.

use tokio::sync::watch;

use super::{Plasma, PlasmaScreen};

/// Plasma with screens set by hand.
pub struct FakePlasma {
    screens: watch::Sender<Vec<PlasmaScreen>>,
}

impl FakePlasma {
    pub fn new(screens: Vec<PlasmaScreen>) -> Self {
        FakePlasma { screens: watch::Sender::new(screens) }
    }

    /// Replaces the screens, as if Plasma reported a change.
    pub fn set_screens(&self, screens: Vec<PlasmaScreen>) {
        self.screens.send_replace(screens);
    }
}

impl Plasma for FakePlasma {
    fn screens(&self) -> watch::Receiver<Vec<PlasmaScreen>> {
        self.screens.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_publishes_changes() {
        let fake = FakePlasma::new(vec![PlasmaScreen::test("DP-2")]);
        let mut rx = fake.screens();
        assert_eq!(rx.borrow_and_update().len(), 1);
        fake.set_screens(vec![PlasmaScreen::test("DP-2"), PlasmaScreen::test("DP-3")]);
        assert!(rx.has_changed().unwrap());
        assert_eq!(rx.borrow_and_update()[1].output, "DP-3");
    }
}
