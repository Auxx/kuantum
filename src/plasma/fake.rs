//! A stand-in for Plasma in tests: the screens are whatever the test sets,
//! and changes apply to them at once.

use std::sync::Mutex;

use tokio::sync::{oneshot, watch};

use super::{OutputChange, Plasma, PlasmaError, PlasmaScreen, check_change};

/// Plasma with screens set by hand.
pub struct FakePlasma {
    screens: watch::Sender<Vec<PlasmaScreen>>,
    applied: Mutex<Vec<(String, OutputChange)>>,
    refuse_next: Mutex<Option<String>>,
}

impl FakePlasma {
    pub fn new(screens: Vec<PlasmaScreen>) -> Self {
        FakePlasma { screens: watch::Sender::new(screens), applied: Mutex::default(), refuse_next: Mutex::default() }
    }

    /// The changes applied so far, in order, as sent (brightness clamped).
    pub fn applied(&self) -> Vec<(String, OutputChange)> {
        self.applied.lock().unwrap().clone()
    }

    /// Makes Plasma refuse the next change that passes the checks, with
    /// this reason.
    pub fn refuse_next(&self, reason: &str) {
        *self.refuse_next.lock().unwrap() = Some(reason.to_owned());
    }

    fn apply_now(&self, output: &str, change: OutputChange) -> Result<(), PlasmaError> {
        let change = check_change(&self.screens.borrow(), output, change)?;
        if let Some(reason) = self.refuse_next.lock().unwrap().take() {
            return Err(PlasmaError::Refused(reason));
        }
        self.screens.send_modify(|screens| {
            let Some(screen) = screens.iter_mut().find(|screen| screen.output == output) else { return };
            match change {
                OutputChange::Brightness(percent) => screen.brightness_percent = Some(percent),
                OutputChange::SdrBrightness(nits) => screen.sdr_brightness_nits = Some(nits),
                OutputChange::PeakOverride(nits) => screen.peak_override_nits = nits,
                OutputChange::Hdr(on) => screen.hdr_on = on,
                OutputChange::DdcCiAllowed(allowed) => screen.ddc_ci_allowed = Some(allowed),
            }
        });
        self.applied.lock().unwrap().push((output.to_owned(), change));
        Ok(())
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

    fn apply(&self, output: &str, change: OutputChange) -> oneshot::Receiver<Result<(), PlasmaError>> {
        let (tx, rx) = oneshot::channel();
        let _ = tx.send(self.apply_now(output, change));
        rx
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

    #[tokio::test]
    async fn fake_apply_updates_screen() {
        let fake = FakePlasma::new(vec![PlasmaScreen::test("DP-2")]);
        let mut rx = fake.screens();
        rx.borrow_and_update();
        assert_eq!(fake.apply("DP-2", OutputChange::Brightness(40)).await.unwrap(), Ok(()));
        assert!(rx.has_changed().unwrap());
        assert_eq!(rx.borrow_and_update()[0].brightness_percent, Some(40));
        assert_eq!(fake.applied(), [(String::from("DP-2"), OutputChange::Brightness(40))]);
    }

    #[tokio::test]
    async fn fake_applies_every_kind() {
        let fake = FakePlasma::new(vec![PlasmaScreen::test("DP-2")]);
        for change in [
            OutputChange::SdrBrightness(250),
            OutputChange::PeakOverride(Some(600)),
            OutputChange::Hdr(false),
            OutputChange::DdcCiAllowed(false),
        ] {
            assert_eq!(fake.apply("DP-2", change).await.unwrap(), Ok(()), "{change:?}");
        }
        let screen = fake.screens().borrow()[0].clone();
        assert_eq!(screen.sdr_brightness_nits, Some(250));
        assert_eq!(screen.peak_override_nits, Some(600));
        assert!(!screen.hdr_on);
        assert_eq!(screen.ddc_ci_allowed, Some(false));
        fake.apply("DP-2", OutputChange::PeakOverride(None)).await.unwrap().unwrap();
        assert_eq!(fake.screens().borrow()[0].peak_override_nits, None);
    }

    #[tokio::test]
    async fn fake_unknown_output_refused() {
        let fake = FakePlasma::new(vec![PlasmaScreen::test("DP-2")]);
        assert_eq!(
            fake.apply("HDMI-9", OutputChange::Hdr(true)).await.unwrap(),
            Err(PlasmaError::Refused(String::from("no screen HDMI-9")))
        );
        assert!(fake.applied().is_empty());
    }

    #[tokio::test]
    async fn fake_refuse_next() {
        let fake = FakePlasma::new(vec![PlasmaScreen::test("DP-2")]);
        fake.refuse_next("Invalid peak brightness override requested");
        assert_eq!(
            fake.apply("DP-2", OutputChange::Hdr(false)).await.unwrap(),
            Err(PlasmaError::Refused(String::from("Invalid peak brightness override requested")))
        );
        assert!(fake.screens().borrow()[0].hdr_on, "nothing changed");
        assert!(fake.applied().is_empty());
        assert_eq!(fake.apply("DP-2", OutputChange::Hdr(false)).await.unwrap(), Ok(()), "only the next");
    }

    #[tokio::test]
    async fn fake_checks_ranges() {
        let fake = FakePlasma::new(vec![PlasmaScreen::test("DP-2")]);
        assert!(matches!(
            fake.apply("DP-2", OutputChange::PeakOverride(Some(2001))).await.unwrap(),
            Err(PlasmaError::Refused(_))
        ));
        fake.apply("DP-2", OutputChange::Brightness(150)).await.unwrap().unwrap();
        assert_eq!(fake.screens().borrow()[0].brightness_percent, Some(100), "clamped");
    }
}
