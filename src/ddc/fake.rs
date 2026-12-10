//! A stand-in for libddcutil in tests: displays set by hand, with settable
//! write delays and failures.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::{DdcBackend, DdcDisplay, DdcError, DdcHandle};

/// One display of `FakeDdc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeDisplay {
    pub bus: u32,
    pub edid_hash: String,
    pub connector: Option<String>,
    pub usable: bool,
    pub brightness: u16,
    pub max_brightness: u16,
    /// How long each write takes.
    pub write_delay: Duration,
    /// How long each read takes.
    pub read_delay: Duration,
    /// The next this many writes fail with `NoReply`.
    pub fail_writes: u32,
    /// Why an unusable display isn't usable; `None` gives a stock reason.
    pub error: Option<String>,
}

impl FakeDisplay {
    /// A usable display on `bus` at 50 of 100, with no connector, delay or
    /// failures, and an EDID hash made from the bus.
    pub fn new(bus: u32) -> Self {
        FakeDisplay {
            bus,
            edid_hash: format!("{bus:016x}"),
            connector: None,
            usable: true,
            brightness: 50,
            max_brightness: 100,
            write_delay: Duration::ZERO,
            read_delay: Duration::ZERO,
            fail_writes: 0,
            error: None,
        }
    }
}

#[derive(Default)]
struct State {
    displays: Vec<FakeDisplay>,
    /// `(bus, value)` of every write that reached a display, in order.
    writes: Vec<(u32, u16)>,
    /// Counts detections: as with libddcutil, a handle from an earlier one
    /// refuses calls.
    generation: u64,
    /// How long `detect` takes, after it has seen the displays.
    detect_delay: Duration,
}

/// libddcutil with displays set by hand. Clones share the displays.
///
/// Like libddcutil, whose redetect closes every open display, `detect`
/// must not run while a handle is open: it panics then, unless
/// [`FakeDdc::allow_detect_with_open_handles`] was called.
#[derive(Clone, Default)]
pub struct FakeDdc {
    state: Arc<Mutex<State>>,
    /// Detections so far.
    detections: Arc<AtomicUsize>,
    /// Handles not yet dropped.
    open_handles: Arc<AtomicUsize>,
    allow_open_handles: Arc<AtomicBool>,
}

impl FakeDdc {
    pub fn new(displays: Vec<FakeDisplay>) -> Self {
        let fake = FakeDdc::default();
        fake.set_displays(displays);
        fake
    }

    /// Replaces the displays, as if monitors were plugged or unplugged.
    /// Handles to a display no longer listed stop answering.
    pub fn set_displays(&self, displays: Vec<FakeDisplay>) {
        self.state.lock().unwrap().displays = displays;
    }

    /// Every write that reached the display on `bus`, in order.
    pub fn writes(&self, bus: u32) -> Vec<u16> {
        let state = self.state.lock().unwrap();
        state.writes.iter().filter(|(b, _)| *b == bus).map(|(_, value)| *value).collect()
    }

    /// The display's brightness now; panics if there is no such display.
    pub fn brightness(&self, bus: u32) -> u16 {
        self.with_display(bus, |display| display.brightness).expect("no such fake display")
    }

    /// Sets the brightness, as if with the monitor's buttons; panics if
    /// there is no such display.
    pub fn set_brightness(&self, bus: u32, value: u16) {
        self.with_display(bus, |display| display.brightness = value).expect("no such fake display");
    }

    /// Makes the next `n` writes to the display fail; panics if there is
    /// no such display.
    pub fn fail_next_writes(&self, bus: u32, n: u32) {
        self.with_display(bus, |display| display.fail_writes = n).expect("no such fake display");
    }

    /// Makes every later `detect` take this long. It sees the displays at
    /// its start, as a detection running while a monitor is plugged in.
    pub fn set_detect_delay(&self, delay: Duration) {
        self.state.lock().unwrap().detect_delay = delay;
    }

    /// How many times `detect` ran.
    pub fn detect_count(&self) -> usize {
        self.detections.load(Ordering::SeqCst)
    }

    /// Lets `detect` run while handles are open, which then refuse calls.
    pub fn allow_detect_with_open_handles(&self) {
        self.allow_open_handles.store(true, Ordering::SeqCst);
    }

    fn with_display<T>(&self, bus: u32, f: impl FnOnce(&mut FakeDisplay) -> T) -> Option<T> {
        self.state.lock().unwrap().displays.iter_mut().find(|display| display.bus == bus).map(f)
    }
}

fn gone(bus: u32) -> DdcError {
    DdcError::NoReply(format!("no display on /dev/i2c-{bus}"))
}

impl DdcBackend for FakeDdc {
    fn detect(&self) -> Vec<DdcDisplay> {
        // Checked before the lock, so the panic doesn't poison it.
        let open = self.open_handles.load(Ordering::SeqCst);
        if open > 0 && !self.allow_open_handles.load(Ordering::SeqCst) {
            panic!("detect with {open} display handles open");
        }
        let mut state = self.state.lock().unwrap();
        state.generation += 1;
        self.detections.fetch_add(1, Ordering::SeqCst);
        let delay = state.detect_delay;
        let displays: Vec<DdcDisplay> = state
            .displays
            .iter()
            .map(|display| DdcDisplay {
                bus: display.bus,
                mfg: String::from("HKC"),
                model: String::from("S2741LM"),
                serial: String::new(),
                edid_hash: display.edid_hash.clone(),
                connector: display.connector.clone(),
                usable: display.usable,
                error: (!display.usable).then(|| {
                    display
                        .error
                        .clone()
                        .unwrap_or_else(|| String::from("DDCRC_INVALID_DISPLAY: fake display without DDC/CI"))
                }),
                brightness: if display.usable { display.brightness } else { 0 },
                max_brightness: if display.usable { display.max_brightness } else { 0 },
            })
            .collect();
        drop(state);
        std::thread::sleep(delay);
        displays
    }

    fn open(&self, bus: u32) -> Result<Box<dyn DdcHandle>, DdcError> {
        match self.with_display(bus, |display| display.usable) {
            Some(true) => {
                let generation = self.state.lock().unwrap().generation;
                self.open_handles.fetch_add(1, Ordering::SeqCst);
                Ok(Box::new(FakeHandle { fake: self.clone(), bus, generation }))
            }
            Some(false) => Err(DdcError::Other(format!("/dev/i2c-{bus} has no DDC/CI"))),
            None => Err(gone(bus)),
        }
    }
}

struct FakeHandle {
    fake: FakeDdc,
    bus: u32,
    /// The detection it was opened after.
    generation: u64,
}

impl FakeHandle {
    fn check_fresh(&self, state: &State) -> Result<(), DdcError> {
        if state.generation == self.generation {
            Ok(())
        } else {
            Err(DdcError::NoReply(format!("/dev/i2c-{}: displays were detected again", self.bus)))
        }
    }
}

impl Drop for FakeHandle {
    fn drop(&mut self) {
        self.fake.open_handles.fetch_sub(1, Ordering::SeqCst);
    }
}

impl DdcHandle for FakeHandle {
    fn read_brightness(&mut self) -> Result<(u16, u16), DdcError> {
        self.check_fresh(&self.fake.state.lock().unwrap())?;
        let delay = self.fake.with_display(self.bus, |display| display.read_delay).ok_or(gone(self.bus))?;
        std::thread::sleep(delay);
        self.fake.with_display(self.bus, |display| (display.brightness, display.max_brightness)).ok_or(gone(self.bus))
    }

    fn write_brightness(&mut self, value: u16) -> Result<(), DdcError> {
        self.check_fresh(&self.fake.state.lock().unwrap())?;
        let delay = self.fake.with_display(self.bus, |display| display.write_delay).ok_or(gone(self.bus))?;
        std::thread::sleep(delay);
        let mut state = self.fake.state.lock().unwrap();
        self.check_fresh(&state)?;
        let display = state.displays.iter_mut().find(|display| display.bus == self.bus).ok_or(gone(self.bus))?;
        if display.fail_writes > 0 {
            display.fail_writes -= 1;
            return Err(DdcError::NoReply(String::from("DDCRC_RETRIES: fake failure")));
        }
        display.brightness = value;
        state.writes.push((self.bus, value));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    fn two_displays() -> FakeDdc {
        FakeDdc::new(vec![FakeDisplay::new(8), FakeDisplay { brightness: 40, ..FakeDisplay::new(9) }])
    }

    #[test]
    fn fake_detect_lists_all() {
        let displays = two_displays().detect();
        assert_eq!(displays.iter().map(|d| d.bus).collect::<Vec<_>>(), [8, 9]);
        assert!(displays.iter().all(|d| d.usable && d.error.is_none()));
        assert_eq!((displays[1].brightness, displays[1].max_brightness), (40, 100));
        assert_eq!(displays[0].edid_hash, FakeDisplay::new(8).edid_hash);
        assert_eq!((displays[0].mfg.as_str(), displays[0].model.as_str()), ("HKC", "S2741LM"));
    }

    #[test]
    fn invalid_display_is_listed() {
        let fake =
            FakeDdc::new(vec![FakeDisplay { usable: false, connector: Some("DP-2".into()), ..FakeDisplay::new(8) }]);
        let displays = fake.detect();
        assert_eq!(displays.len(), 1);
        assert!(!displays[0].usable);
        assert!(displays[0].error.is_some());
        assert_eq!(displays[0].connector.as_deref(), Some("DP-2"));
    }

    #[test]
    fn fake_write_then_read() {
        let fake = two_displays();
        let mut handle = fake.open(9).unwrap();
        handle.write_brightness(70).unwrap();
        assert_eq!(handle.read_brightness().unwrap(), (70, 100));
        assert_eq!(fake.brightness(9), 70);
        assert_eq!(fake.writes(9), [70]);
        assert!(fake.writes(8).is_empty());
        fake.set_brightness(9, 20);
        assert_eq!(handle.read_brightness().unwrap(), (20, 100));
        assert_eq!(fake.writes(9), [70]);
    }

    #[test]
    fn fake_write_delay_is_applied() {
        let fake = FakeDdc::new(vec![FakeDisplay { write_delay: Duration::from_millis(50), ..FakeDisplay::new(8) }]);
        let mut handle = fake.open(8).unwrap();
        let start = Instant::now();
        handle.write_brightness(10).unwrap();
        assert!(start.elapsed() >= Duration::from_millis(50));
    }

    #[test]
    fn fake_failures_then_success() {
        let fake = two_displays();
        let mut handle = fake.open(8).unwrap();
        fake.fail_next_writes(8, 1);
        assert!(matches!(handle.write_brightness(30), Err(DdcError::NoReply(_))));
        assert!(fake.writes(8).is_empty());
        handle.write_brightness(30).unwrap();
        assert_eq!(fake.writes(8), [30]);
    }

    #[test]
    fn fake_open_unusable_fails() {
        let fake = FakeDdc::new(vec![FakeDisplay { usable: false, ..FakeDisplay::new(8) }]);
        assert!(fake.open(8).is_err());
        assert!(fake.open(5).is_err());
    }

    #[test]
    fn fake_detect_makes_handles_stale() {
        let fake = two_displays();
        fake.allow_detect_with_open_handles();
        let mut handle = fake.open(8).unwrap();
        fake.detect();
        assert!(matches!(handle.write_brightness(30), Err(DdcError::NoReply(_))));
        assert!(matches!(handle.read_brightness(), Err(DdcError::NoReply(_))));
        assert!(fake.writes(8).is_empty());
        fake.open(8).unwrap().write_brightness(30).unwrap();
        assert_eq!(fake.writes(8), [30]);
    }

    #[test]
    #[should_panic(expected = "handles open")]
    fn fake_detect_with_open_handle_panics() {
        let fake = two_displays();
        let _handle = fake.open(8).unwrap();
        fake.detect();
    }

    #[test]
    fn fake_detect_after_handles_dropped() {
        let fake = two_displays();
        drop(fake.open(8).unwrap());
        fake.detect();
        fake.detect();
        assert_eq!(fake.detect_count(), 2);
    }

    #[test]
    fn fake_unusable_error_is_settable() {
        let fake = FakeDdc::new(vec![FakeDisplay {
            usable: false,
            error: Some(String::from("Permission denied")),
            ..FakeDisplay::new(8)
        }]);
        assert_eq!(fake.detect()[0].error.as_deref(), Some("Permission denied"));
    }

    #[test]
    fn fake_removed_display_stops_answering() {
        let fake = two_displays();
        let mut handle = fake.open(9).unwrap();
        fake.set_displays(vec![FakeDisplay::new(8)]);
        assert!(matches!(handle.write_brightness(30), Err(DdcError::NoReply(_))));
        assert!(matches!(handle.read_brightness(), Err(DdcError::NoReply(_))));
    }
}
