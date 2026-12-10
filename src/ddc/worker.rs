//! One worker thread per DDC/CI display (REQ-MON-006): it keeps the display
//! open, writes only the newest value, retries a failed write once and
//! reports every result, so displays change in parallel and a slow one never
//! holds up another.

use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use tokio::sync::mpsc::UnboundedSender;

use super::DdcHandle;

/// How long a worker waits before retrying a failed write.
const RETRY_DELAY: Duration = Duration::from_millis(100);

/// What a worker reports to the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerEvent {
    /// The display took `value`.
    Written { bus: u32, value: u16 },
    /// The display's brightness, read on `refresh`.
    Read { bus: u32, value: u16, max: u16 },
    /// A write failed, and so did its retry.
    WriteFailed { bus: u32, error: String },
    /// A read for `refresh` failed.
    ReadFailed { bus: u32, error: String },
}

/// What is waiting for the thread.
#[derive(Default)]
struct Mailbox {
    /// The newest value not yet being written.
    write: Option<u16>,
    refresh: bool,
    /// Stop once the waiting write, if any, is done.
    finish: bool,
    stop: bool,
}

type Shared = Arc<(Mutex<Mailbox>, Condvar)>;

/// The thread that drives one display. Dropping it stops the thread after
/// its current operation and waits for it: that can block for as long as
/// one DDC/CI call (seconds on a display that doesn't answer), so drop
/// workers off the async runtime, e.g. in `spawn_blocking` (AC-MON-006.5).
pub struct Worker {
    shared: Shared,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// Starts the thread `ddc-<bus>`, which owns `handle` and sends its
    /// results to `events`.
    pub fn spawn(bus: u32, handle: Box<dyn DdcHandle>, events: UnboundedSender<WorkerEvent>) -> Worker {
        let shared: Shared = Arc::default();
        let thread = std::thread::Builder::new()
            .name(format!("ddc-{bus}"))
            .spawn({
                let shared = shared.clone();
                move || run(bus, handle, &shared, &events)
            })
            .expect("can't start a DDC/CI worker thread");
        Worker { shared, thread: Some(thread) }
    }

    /// Asks for `value` to be written, replacing any value still waiting.
    pub fn write(&self, value: u16) {
        self.update(|mailbox| mailbox.write = Some(value));
    }

    /// Asks for a read of the brightness, after any waiting write.
    pub fn refresh(&self) {
        self.update(|mailbox| mailbox.refresh = true);
    }

    /// Stops the workers once each has written its waiting value, if any,
    /// and waits for them; the displays finish in parallel. A waiting read
    /// is skipped. Blocking, as dropping is.
    pub fn finish_all(mut workers: Vec<Worker>) {
        for worker in &workers {
            worker.update(|mailbox| mailbox.finish = true);
        }
        for worker in &mut workers {
            if let Some(thread) = worker.thread.take() {
                let _ = thread.join();
            }
        }
    }

    fn update(&self, f: impl FnOnce(&mut Mailbox)) {
        let (mailbox, wake) = &*self.shared;
        f(&mut mailbox.lock().unwrap());
        wake.notify_one();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.update(|mailbox| mailbox.stop = true);
        if let Some(thread) = self.thread.take() {
            // A panic on the thread was already reported by the panic hook.
            let _ = thread.join();
        }
    }
}

enum Job {
    Write(u16),
    Read,
}

/// The next job, waiting for one; `None` once the worker is stopped, or
/// finished with no write waiting. A waiting write goes before a read.
fn next_job(shared: &Shared) -> Option<Job> {
    let (mailbox, wake) = &**shared;
    let mut mailbox =
        wake.wait_while(mailbox.lock().unwrap(), |m| !m.stop && !m.finish && m.write.is_none() && !m.refresh).unwrap();
    if mailbox.stop {
        None
    } else if let Some(value) = mailbox.write.take() {
        Some(Job::Write(value))
    } else if mailbox.finish {
        None
    } else {
        mailbox.refresh = false;
        Some(Job::Read)
    }
}

fn run(bus: u32, mut handle: Box<dyn DdcHandle>, shared: &Shared, events: &UnboundedSender<WorkerEvent>) {
    while let Some(job) = next_job(shared) {
        let event = match job {
            Job::Write(value) => match write_with_retry(&mut *handle, value, shared) {
                Some(Ok(value)) => WorkerEvent::Written { bus, value },
                Some(Err(error)) => {
                    tracing::warn!("/dev/i2c-{bus}: write failed twice: {error}");
                    WorkerEvent::WriteFailed { bus, error }
                }
                None => break,
            },
            Job::Read => match handle.read_brightness() {
                // A write that came in during the read makes the value
                // stale: read again after the write instead.
                Ok(_) if overtaken(shared) => continue,
                Ok((value, max)) => WorkerEvent::Read { bus, value, max },
                Err(err) => {
                    tracing::warn!("/dev/i2c-{bus}: read failed: {err}");
                    WorkerEvent::ReadFailed { bus, error: err.to_string() }
                }
            },
        };
        // The engine is gone only while the service shuts down.
        let _ = events.send(event);
    }
}

/// Whether a write is waiting; if so, asks for the read again.
fn overtaken(shared: &Shared) -> bool {
    let mut mailbox = shared.0.lock().unwrap();
    if mailbox.write.is_some() {
        mailbox.refresh = true;
    }
    mailbox.write.is_some()
}

/// Writes `value`; on failure waits `RETRY_DELAY` and writes the newest
/// value then waiting (or `value` again) once more. The value written, or
/// the error; `None` if the worker was stopped while waiting to retry.
fn write_with_retry(handle: &mut dyn DdcHandle, value: u16, shared: &Shared) -> Option<Result<u16, String>> {
    if handle.write_brightness(value).is_ok() {
        return Some(Ok(value));
    }
    let (mailbox, wake) = &**shared;
    let (mut mailbox, _) = wake.wait_timeout_while(mailbox.lock().unwrap(), RETRY_DELAY, |m| !m.stop).unwrap();
    if mailbox.stop {
        return None;
    }
    let value = mailbox.write.take().unwrap_or(value);
    drop(mailbox);
    Some(handle.write_brightness(value).map(|()| value).map_err(|err| err.to_string()))
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    use super::*;
    use crate::ddc::DdcBackend;
    use crate::ddc::fake::{FakeDdc, FakeDisplay};

    fn display(bus: u32, delay_ms: u64) -> FakeDisplay {
        FakeDisplay { write_delay: Duration::from_millis(delay_ms), ..FakeDisplay::new(bus) }
    }

    fn start(fake: &FakeDdc, bus: u32, events: &UnboundedSender<WorkerEvent>) -> Worker {
        Worker::spawn(bus, fake.open(bus).unwrap(), events.clone())
    }

    /// The next event, waiting up to `timeout`.
    fn next_within(rx: &mut UnboundedReceiver<WorkerEvent>, timeout: Duration) -> Option<WorkerEvent> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Ok(event) = rx.try_recv() {
                return Some(event);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn next(rx: &mut UnboundedReceiver<WorkerEvent>) -> WorkerEvent {
        next_within(rx, Duration::from_secs(5)).expect("no event within 5 s")
    }

    #[test]
    fn ac_mon_006_1_write_reaches_display() {
        let fake = FakeDdc::new(vec![display(8, 0)]);
        let (tx, mut rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        worker.write(70);
        assert_eq!(next(&mut rx), WorkerEvent::Written { bus: 8, value: 70 });
        assert_eq!(fake.writes(8), [70]);
        assert_eq!(fake.brightness(8), 70);
    }

    #[test]
    fn ac_mon_006_2_latest_value_wins() {
        let fake = FakeDdc::new(vec![display(8, 50)]);
        let (tx, mut rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        for value in 1..=40 {
            worker.write(value);
            std::thread::sleep(Duration::from_millis(5));
        }
        while next(&mut rx) != (WorkerEvent::Written { bus: 8, value: 40 }) {}
        let writes = fake.writes(8);
        assert_eq!(writes.last(), Some(&40));
        assert!(writes.len() < 15, "{} writes: {writes:?}", writes.len());
    }

    #[test]
    fn ac_mon_006_4_retry_once() {
        let fake = FakeDdc::new(vec![display(8, 0)]);
        fake.fail_next_writes(8, 1);
        let (tx, mut rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        worker.write(30);
        assert_eq!(next(&mut rx), WorkerEvent::Written { bus: 8, value: 30 });
        assert_eq!(next_within(&mut rx, Duration::from_millis(300)), None);
        assert_eq!(fake.writes(8), [30]);
    }

    #[test]
    fn ac_mon_006_4_retry_sends_newest_value() {
        let fake = FakeDdc::new(vec![display(8, 0)]);
        fake.fail_next_writes(8, 1);
        let (tx, mut rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        worker.write(30);
        std::thread::sleep(Duration::from_millis(30));
        worker.write(35);
        assert_eq!(next(&mut rx), WorkerEvent::Written { bus: 8, value: 35 });
        assert_eq!(next_within(&mut rx, Duration::from_millis(300)), None);
        assert_eq!(fake.writes(8), [35]);
    }

    #[test]
    fn ac_mon_006_4_failed_after_retry() {
        let fake = FakeDdc::new(vec![display(8, 0)]);
        fake.fail_next_writes(8, 2);
        let (tx, mut rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        worker.write(30);
        assert!(matches!(next(&mut rx), WorkerEvent::WriteFailed { bus: 8, .. }));
        assert!(fake.writes(8).is_empty());
    }

    #[test]
    fn ac_mon_006_4_success_after_failure() {
        let fake = FakeDdc::new(vec![display(8, 0)]);
        fake.fail_next_writes(8, 2);
        let (tx, mut rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        worker.write(30);
        assert!(matches!(next(&mut rx), WorkerEvent::WriteFailed { bus: 8, .. }));
        worker.write(40);
        assert_eq!(next(&mut rx), WorkerEvent::Written { bus: 8, value: 40 });
    }

    #[test]
    fn ac_mon_006_5_slow_display_does_not_block() {
        let fake = FakeDdc::new(vec![display(8, 2000), display(9, 10)]);
        let (tx, mut rx) = unbounded_channel();
        let slow = start(&fake, 8, &tx);
        let fast = start(&fake, 9, &tx);
        let begin = Instant::now();
        slow.write(10);
        fast.write(20);
        assert_eq!(next(&mut rx), WorkerEvent::Written { bus: 9, value: 20 });
        // Far below the slow display's 2 s write, with room for a busy runner.
        assert!(begin.elapsed() < Duration::from_millis(500), "took {:?}", begin.elapsed());
    }

    #[test]
    fn ac_nf_1_3_two_displays_in_parallel() {
        let fake = FakeDdc::new(vec![display(8, 100), display(9, 100)]);
        let (tx, mut rx) = unbounded_channel();
        let first = start(&fake, 8, &tx);
        let second = start(&fake, 9, &tx);
        let begin = Instant::now();
        first.write(10);
        second.write(20);
        let mut events = [next(&mut rx), next(&mut rx)];
        let elapsed = begin.elapsed();
        events.sort_by_key(|event| match event {
            WorkerEvent::Written { bus, .. } => *bus,
            other => panic!("unexpected {other:?}"),
        });
        assert_eq!(events, [WorkerEvent::Written { bus: 8, value: 10 }, WorkerEvent::Written { bus: 9, value: 20 }]);
        // Two writes in turn would take 200 ms; room for a busy runner.
        assert!(elapsed < Duration::from_millis(250), "took {elapsed:?}");
    }

    #[test]
    fn refresh_after_pending_write() {
        let fake = FakeDdc::new(vec![display(8, 50)]);
        let (tx, mut rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        worker.write(10);
        std::thread::sleep(Duration::from_millis(10));
        worker.write(20);
        worker.refresh();
        assert_eq!(next(&mut rx), WorkerEvent::Written { bus: 8, value: 10 });
        assert_eq!(next(&mut rx), WorkerEvent::Written { bus: 8, value: 20 });
        assert_eq!(next(&mut rx), WorkerEvent::Read { bus: 8, value: 20, max: 100 });
    }

    #[test]
    fn read_overtaken_by_write_is_read_again() {
        let fake = FakeDdc::new(vec![FakeDisplay { read_delay: Duration::from_millis(100), ..display(8, 0) }]);
        let (tx, mut rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        worker.refresh();
        std::thread::sleep(Duration::from_millis(20));
        worker.write(80);
        assert_eq!(next(&mut rx), WorkerEvent::Written { bus: 8, value: 80 });
        assert_eq!(next(&mut rx), WorkerEvent::Read { bus: 8, value: 80, max: 100 });
        assert_eq!(next_within(&mut rx, Duration::from_millis(300)), None);
    }

    #[test]
    fn refresh_reads_buttons_change() {
        let fake = FakeDdc::new(vec![display(8, 0)]);
        let (tx, mut rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        fake.set_brightness(8, 33);
        worker.refresh();
        assert_eq!(next(&mut rx), WorkerEvent::Read { bus: 8, value: 33, max: 100 });
    }

    #[test]
    fn failed_read_is_reported() {
        let fake = FakeDdc::new(vec![display(8, 0)]);
        let (tx, mut rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        fake.set_displays(vec![]);
        worker.refresh();
        assert!(matches!(next(&mut rx), WorkerEvent::ReadFailed { bus: 8, .. }));
    }

    #[test]
    fn drop_during_write_joins() {
        let fake = FakeDdc::new(vec![display(8, 200)]);
        let (tx, mut rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        worker.write(10);
        std::thread::sleep(Duration::from_millis(20));
        worker.write(20);
        drop(worker);
        assert_eq!(fake.writes(8), [10]);
        assert_eq!(rx.try_recv(), Ok(WorkerEvent::Written { bus: 8, value: 10 }));
    }

    #[test]
    fn finish_writes_waiting_value() {
        let fake = FakeDdc::new(vec![display(8, 200), display(9, 200)]);
        let (tx, _rx) = unbounded_channel();
        let (first, second) = (start(&fake, 8, &tx), start(&fake, 9, &tx));
        first.write(10);
        second.write(30);
        std::thread::sleep(Duration::from_millis(20));
        first.write(20);
        second.write(40);
        let begin = Instant::now();
        Worker::finish_all(vec![first, second]);
        assert_eq!(fake.writes(8), [10, 20]);
        assert_eq!(fake.writes(9), [30, 40]);
        // The two displays finish in parallel: about 380 ms, not 760.
        assert!(begin.elapsed() < Duration::from_millis(700), "took {:?}", begin.elapsed());
    }

    #[test]
    fn finish_skips_waiting_refresh() {
        let fake = FakeDdc::new(vec![FakeDisplay { read_delay: Duration::from_millis(500), ..display(8, 0) }]);
        let (tx, _rx) = unbounded_channel();
        let worker = start(&fake, 8, &tx);
        let begin = Instant::now();
        worker.refresh();
        Worker::finish_all(vec![worker]);
        // At most the one read already started.
        assert!(begin.elapsed() < Duration::from_millis(900), "took {:?}", begin.elapsed());
    }
}
