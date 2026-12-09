//! Throwaway spike for plan 02: libddcutil called in-process from Rust.
//!
//! Usage:
//!   ddc-spike [--no-config] [--quiet] detect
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let no_config = args.iter().any(|a| a == "--no-config");
    let quiet = args.iter().any(|a| a == "--quiet");
    let rest: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with("--")).collect();
    let start = Instant::now();
    init(no_config, quiet);
    match rest.as_slice() {
        ["detect"] => detect(),
        _ => {
            eprintln!("usage: ddc-spike [--no-config] [--quiet] detect");
            std::process::exit(2);
        }
    }
    println!("total {}", ms(start.elapsed()));
}
