//! Throwaway spike for plan 02: libddcutil called in-process from Rust.
//!
//! Usage:
//!   ddc-spike [--no-config] [--quiet] detect
//!   ddc-spike [--no-config] [--quiet] write <value>
//!   ddc-spike [--no-config] [--quiet] drag [--no-verify] <from> <to>
//!   ddc-spike [--no-config] [--quiet] soak <seconds>
//!
//! `--no-config` passes DDCA_INIT_OPTIONS_DISABLE_CONFIG_FILE, `--quiet`
//! passes DDCA_SYSLOG_NEVER (otherwise DDCA_SYSLOG_NOT_SET, the library's
//! default). `DDC_SPIKE_LIBOPTS` is passed to `ddca_init2` as libopts.

mod ffi;

use std::ffi::CStr;
use std::ptr;
use std::time::{Duration, Instant};

use ffi::*;

const BRIGHTNESS: u8 = 0x10;

fn ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1000.0)
}

/// One display as the info list and `ddca_get_display_info2` give it.
struct Display {
    dref: DDCA_Display_Ref,
    dispno: i32,
    bus: i32,
    model: String,
}

fn init(no_config: bool, quiet: bool) {
    let version = unsafe { CStr::from_ptr(ddca_ddcutil_version_string()) };
    println!("libddcutil {}", version.to_string_lossy());
    let opts = if no_config {
        DDCA_INIT_OPTIONS_DISABLE_CONFIG_FILE
    } else {
        DDCA_INIT_OPTIONS_NONE
    };
    let syslog = if quiet { DDCA_SYSLOG_NEVER } else { DDCA_SYSLOG_NOT_SET };
    let mut msgs: *mut *mut std::ffi::c_char = ptr::null_mut();
    let t = Instant::now();
    let libopts = std::env::var("DDC_SPIKE_LIBOPTS").ok().map(|s| std::ffi::CString::new(s).unwrap());
    let libopts_ptr = libopts.as_ref().map_or(ptr::null(), |s| s.as_ptr());
    let rc = unsafe { ddca_init2(libopts_ptr, syslog, opts, &mut msgs) };
    println!(
        "ddca_init2(libopts={libopts:?}, opts={opts}, syslog={syslog}) -> {} in {}",
        rc_name(rc),
        ms(t.elapsed())
    );
    if !msgs.is_null() {
        let mut i = 0;
        loop {
            let m = unsafe { *msgs.add(i) };
            if m.is_null() {
                break;
            }
            println!("  init msg: {}", unsafe { CStr::from_ptr(m) }.to_string_lossy());
            unsafe { libc_free(m.cast()) };
            i += 1;
        }
        unsafe { libc_free(msgs.cast()) };
    }
    println!("verify enabled by default: {}", unsafe { ddca_is_verify_enabled() });
}

unsafe extern "C" {
    #[link_name = "free"]
    fn libc_free(p: *mut std::ffi::c_void);
}

/// Lists every display, valid or not, printing what identifies each.
fn list(verbose: bool) -> Vec<Display> {
    let mut dlist: *mut DDCA_Display_Info_List = ptr::null_mut();
    let t = Instant::now();
    let rc = unsafe { ddca_get_display_info_list2(true, &mut dlist) };
    let took = t.elapsed();
    let ct = unsafe { (*dlist).ct } as usize;
    println!(
        "ddca_get_display_info_list2(include_invalid=true) -> {}, {ct} displays in {}",
        rc_name(rc),
        ms(took)
    );
    let infos = unsafe { std::slice::from_raw_parts((*dlist).info.as_ptr(), ct) };
    let mut out = Vec::new();
    for info in infos {
        let mut i2: *mut DDCA_Display_Info2 = ptr::null_mut();
        let rc2 = unsafe { ddca_get_display_info2(info.dref, &mut i2) };
        let (connector, found_by, conn_id) = if rc2 == 0 {
            let i2r = unsafe { &*i2 };
            let r = (
                c_field(&i2r.drm_card_connector),
                i2r.drm_card_connector_found_by,
                i2r.drm_connector_id,
            );
            unsafe { ddca_free_display_info2(i2) };
            r
        } else {
            (format!("<ddca_get_display_info2: {}>", rc_name(rc2)), -1, -1)
        };
        let valid = unsafe { ddca_validate_display_ref(info.dref, true) };
        let model = c_field(&info.model_name);
        if verbose {
            let edid16: String = info.edid_bytes[..16].iter().map(|b| format!("{b:02x}")).collect();
            println!(
                "  dispno {:>2}  bus /dev/i2c-{}  mfg {:?} model {:?} sn {:?} product 0x{:04x} mccs {}.{}",
                info.dispno,
                info.path.path,
                c_field(&info.mfg_id),
                model,
                c_field(&info.sn),
                info.product_code,
                info.vcp_version.major,
                info.vcp_version.minor
            );
            println!(
                "     edid[0..16] {edid16}  edid[0..128] differs-hash {:016x}",
                fnv(&info.edid_bytes)
            );
            println!(
                "     drm connector {connector:?} (found_by {found_by}: 0=not found 1=by busno 2=by edid, connector_id {conn_id})"
            );
            println!("     ddca_validate_display_ref(require_not_asleep) -> {}", rc_name(valid));
        }
        out.push(Display {
            dref: info.dref,
            dispno: info.dispno,
            bus: info.path.path,
            model,
        });
    }
    unsafe { ddca_free_display_info_list(dlist) };
    out
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

fn open(d: &Display) -> Result<DDCA_Display_Handle, i32> {
    let mut dh: DDCA_Display_Handle = ptr::null_mut();
    let t = Instant::now();
    let rc = unsafe { ddca_open_display2(d.dref, false, &mut dh) };
    println!("  open /dev/i2c-{} -> {} in {}", d.bus, rc_name(rc), ms(t.elapsed()));
    if rc == 0 { Ok(dh) } else { Err(rc) }
}

fn close(d: &Display, dh: DDCA_Display_Handle) {
    let rc = unsafe { ddca_close_display(dh) };
    if rc != 0 {
        println!("  close /dev/i2c-{} -> {}", d.bus, rc_name(rc));
    }
}

/// Reads 0x10: (current, max).
fn read(dh: DDCA_Display_Handle) -> Result<(u16, u16), i32> {
    let mut v = DDCA_Non_Table_Vcp_Value::default();
    let rc = unsafe { ddca_get_non_table_vcp_value(dh, BRIGHTNESS, &mut v) };
    if rc == 0 {
        Ok((u16::from(v.sh) << 8 | u16::from(v.sl), u16::from(v.mh) << 8 | u16::from(v.ml)))
    } else {
        Err(rc)
    }
}

fn detect() {
    let displays = list(true);
    for d in &displays {
        println!("display {} (/dev/i2c-{}, {}):", d.dispno, d.bus, d.model);
        match open(d) {
            Ok(dh) => {
                let t = Instant::now();
                let r = read(dh);
                let took = t.elapsed();
                match r {
                    Ok((cur, max)) => println!("  read 0x10 -> current {cur}, max {max} in {}", ms(took)),
                    Err(rc) => println!("  read 0x10 -> {} in {}", rc_name(rc), ms(took)),
                }
                let t = Instant::now();
                close(d, dh);
                println!("  close in {}", ms(t.elapsed()));
            }
            Err(_) => {}
        }
    }
    let t = Instant::now();
    let rc = unsafe { ddca_redetect_displays() };
    println!("ddca_redetect_displays -> {} in {}", rc_name(rc), ms(t.elapsed()));
    list(true);
}

/// Raw libddcutil pointers moved to another thread. libddcutil 2.x+ is
/// documented as thread safe; whether a handle opened in one thread works in
/// another is one of the things `write` checks.
#[derive(Clone, Copy)]
struct SendPtr(*mut std::ffi::c_void);
unsafe impl Send for SendPtr {}
impl SendPtr {
    fn get(self) -> *mut std::ffi::c_void {
        self.0
    }
}

/// Writes 0x10 and returns (rc, how long the call took).
fn write_one(dh: DDCA_Display_Handle, value: u16) -> (i32, Duration) {
    let t = Instant::now();
    let rc = unsafe { ddca_set_non_table_vcp_value(dh, BRIGHTNESS, (value >> 8) as u8, value as u8) };
    (rc, t.elapsed())
}

fn set_verify(on: bool) {
    unsafe { ddca_enable_verify(on) };
}

fn valid_displays() -> Vec<Display> {
    list(false).into_iter().filter(|d| d.dispno > 0).collect()
}

/// Reads every display's current brightness on its own open handle.
fn originals(displays: &[Display]) -> Vec<u16> {
    displays
        .iter()
        .map(|d| {
            let dh = open(d).expect("open");
            let (cur, _) = read(dh).expect("read original brightness");
            close(d, dh);
            println!("  original /dev/i2c-{}: {cur}", d.bus);
            cur
        })
        .collect()
}

/// Restores every display's original brightness (verify on), retrying once.
fn restore(displays: &[Display], orig: &[u16]) {
    set_verify(true);
    for (d, &v) in displays.iter().zip(orig) {
        let Ok(dh) = open(d) else { continue };
        let mut rc = write_one(dh, v).0;
        if rc != 0 {
            rc = write_one(dh, v).0;
        }
        let now = read(dh).map(|r| r.0);
        println!("  restore /dev/i2c-{} to {v} -> {} (reads {:?})", d.bus, rc_name(rc), now);
        close(d, dh);
    }
}

/// `write <value>`: alternates each display between <value> and its original
/// four times per mode; modes are sequential/parallel x verify on/off.
fn write_cmd(value: u16) {
    let displays = valid_displays();
    let orig = originals(&displays);
    let rounds = 4;

    for verify in [true, false] {
        // Sequential: both displays opened once in this thread.
        set_verify(verify);
        let handles: Vec<_> = displays.iter().map(|d| open(d).expect("open")).collect();
        println!("sequential, verify {verify}:");
        let t_all = Instant::now();
        for round in 0..rounds {
            for (i, (d, &dh)) in displays.iter().zip(&handles).enumerate() {
                let v = if round % 2 == 0 { value } else { orig[i] };
                let (rc, took) = write_one(dh, v);
                println!("  /dev/i2c-{} <- {v}: {} in {}", d.bus, rc_name(rc), ms(took));
            }
        }
        println!("  {} writes in {}", rounds * displays.len(), ms(t_all.elapsed()));

        // Handle opened here, used from another thread.
        let (d0, dh0) = (&displays[0], SendPtr(handles[0]));
        let v0 = orig[0];
        let r = std::thread::spawn(move || {
            set_verify(verify);
            write_one(dh0.get(), v0)
        })
        .join()
        .unwrap();
        println!(
            "  handle opened in main thread, written from another: /dev/i2c-{} <- {v0}: {} in {}",
            d0.bus,
            rc_name(r.0),
            ms(r.1)
        );
        for (d, dh) in displays.iter().zip(handles) {
            close(d, dh);
        }

        // Parallel: one thread per display, each opens its own handle.
        println!("parallel, verify {verify}:");
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(displays.len()));
        let t_all = Instant::now();
        let threads: Vec<_> = displays
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let dref = SendPtr(d.dref);
                let bus = d.bus;
                let o = orig[i];
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    set_verify(verify);
                    let mut dh: DDCA_Display_Handle = ptr::null_mut();
                    let rc = unsafe { ddca_open_display2(dref.get(), false, &mut dh) };
                    assert_eq!(rc, 0, "open in thread: {}", rc_name(rc));
                    barrier.wait();
                    let mut lines = Vec::new();
                    for round in 0..rounds {
                        let v = if round % 2 == 0 { value } else { o };
                        let (rc, took) = write_one(dh, v);
                        lines.push(format!(
                            "  /dev/i2c-{bus} <- {v}: {} in {} (at {})",
                            rc_name(rc),
                            ms(took),
                            ms(t_all.elapsed())
                        ));
                    }
                    unsafe { ddca_close_display(dh) };
                    lines
                })
            })
            .collect();
        for t in threads {
            for l in t.join().unwrap() {
                println!("{l}");
            }
        }
        println!("  {} writes in {}", rounds * displays.len(), ms(t_all.elapsed()));
    }
    restore(&displays, &orig);
}

/// One-slot mailbox: the newest value replaces an unsent one.
struct Mailbox {
    slot: std::sync::Mutex<(Option<u16>, bool)>,
    cv: std::sync::Condvar,
}

/// `drag <from> <to>`: a producer sends 40 values from <from> to <to> over
/// 2 s; one thread per display writes the newest value whenever it is free.
fn drag_cmd(from: u16, to: u16, verify: bool) {
    use std::sync::Arc;
    let displays = valid_displays();
    let orig = originals(&displays);
    let start = Instant::now();
    let boxes: Vec<Arc<Mailbox>> = displays
        .iter()
        .map(|_| Arc::new(Mailbox { slot: std::sync::Mutex::new((None, false)), cv: std::sync::Condvar::new() }))
        .collect();
    let workers: Vec<_> = displays
        .iter()
        .zip(&boxes)
        .map(|(d, mb)| {
            let dref = SendPtr(d.dref);
            let mb = mb.clone();
            std::thread::spawn(move || {
                set_verify(verify);
                let mut dh: DDCA_Display_Handle = ptr::null_mut();
                let rc = unsafe { ddca_open_display2(dref.get(), false, &mut dh) };
                assert_eq!(rc, 0, "open in worker: {}", rc_name(rc));
                let mut writes = Vec::new();
                loop {
                    let v = {
                        let mut g = mb.slot.lock().unwrap();
                        while g.0.is_none() && !g.1 {
                            g = mb.cv.wait(g).unwrap();
                        }
                        match g.0.take() {
                            Some(v) => v,
                            None => break,
                        }
                    };
                    let (rc, took) = write_one(dh, v);
                    writes.push((v, rc, took, start.elapsed()));
                }
                unsafe { ddca_close_display(dh) };
                writes
            })
        })
        .collect();
    let n = 40u16;
    let mut last_sent = Duration::ZERO;
    for k in 0..n {
        let v = (i32::from(from) + (i32::from(to) - i32::from(from)) * i32::from(k + 1) / i32::from(n)) as u16;
        for mb in &boxes {
            mb.slot.lock().unwrap().0 = Some(v);
            mb.cv.notify_one();
        }
        last_sent = start.elapsed();
        std::thread::sleep(Duration::from_millis(50));
    }
    for mb in &boxes {
        mb.slot.lock().unwrap().1 = true;
        mb.cv.notify_one();
    }
    println!("drag {from} -> {to}, verify {verify}: 40 values, last sent at {}", ms(last_sent));
    for (d, w) in displays.iter().zip(workers) {
        let writes = w.join().unwrap();
        let errors = writes.iter().filter(|w| w.1 != 0).count();
        let last = writes.last().map(|w| w.3).unwrap_or_default();
        let durs: Vec<f64> = writes.iter().map(|w| w.2.as_secs_f64() * 1000.0).collect();
        let avg = durs.iter().sum::<f64>() / durs.len().max(1) as f64;
        let max = durs.iter().cloned().fold(0.0, f64::max);
        println!(
            "  /dev/i2c-{}: {} writes, {errors} errors, write avg {avg:.1} ms max {max:.1} ms, last write ({:?}) done at {}, {} after the last value",
            d.bus,
            writes.len(),
            writes.last().map(|w| w.0),
            ms(last),
            ms(last.saturating_sub(last_sent))
        );
        for (v, rc, took, at) in &writes {
            if *rc != 0 {
                println!("    {v}: {} in {} at {}", rc_name(*rc), ms(*took), ms(*at));
            }
        }
    }
    restore(&displays, &orig);
}

/// `soak <seconds>`: opens every display once, then every 500 ms writes its
/// original brightness back (no visible change, verify off) and logs each
/// result, so a monitor can be put in standby while its handle is open.
fn soak_cmd(seconds: u64) {
    let displays = valid_displays();
    let orig = originals(&displays);
    set_verify(false);
    let handles: Vec<_> = displays.iter().map(|d| open(d).expect("open")).collect();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(seconds) {
        for ((d, &dh), &v) in displays.iter().zip(&handles).zip(&orig) {
            let (rc, took) = write_one(dh, v);
            println!("  {:>8} /dev/i2c-{} <- {v}: {} in {}", ms(start.elapsed()), d.bus, rc_name(rc), ms(took));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    for (d, dh) in displays.iter().zip(handles) {
        close(d, dh);
    }
    let t = Instant::now();
    let rc = unsafe { ddca_redetect_displays() };
    println!("ddca_redetect_displays -> {} in {}", rc_name(rc), ms(t.elapsed()));
    list(true);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let no_config = args.iter().any(|a| a == "--no-config");
    let quiet = args.iter().any(|a| a == "--quiet");
    let rest: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with("--")).collect();
    let start = Instant::now();
    init(no_config, quiet);
    match rest.as_slice() {
        ["detect"] => detect(),
        ["soak", n] => soak_cmd(n.parse().expect("seconds")),
        ["write", v] => write_cmd(v.parse().expect("value")),
        ["drag", a, b] => drag_cmd(a.parse().expect("from"), b.parse().expect("to"), !args.iter().any(|a| a == "--no-verify")),
        _ => {
            eprintln!("usage: ddc-spike [--no-config] [--quiet] detect | write <value> | drag [--no-verify] <from> <to> | soak <seconds>");
            std::process::exit(2);
        }
    }
    println!("total {}", ms(start.elapsed()));
}
