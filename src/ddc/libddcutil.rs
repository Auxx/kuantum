//! `DdcBackend` over libddcutil, loaded in the service's own process
//! (D-2.1, AC-MON-002.1).

use std::ffi::{CStr, c_char};
use std::ptr;
use std::sync::{Arc, Mutex, OnceLock};

use super::ffi::{self, DDCA_Display_Handle, DDCA_Display_Ref, DDCA_Status};
use super::{DdcBackend, DdcDisplay, DdcError, DdcHandle, connector_from_drm};
use crate::edid;

/// VCP feature code of brightness.
const BRIGHTNESS: u8 = 0x10;

/// Quiet, independent of the user's `ddcutilrc`, and as fast as the
/// default (report § 2).
const INIT_OPTIONS: &CStr = c"--enable-dynamic-sleep --syslog NEVER";

/// libddcutil, initialised by the first `detect`. There is only ever one
/// (`get`), so it can't be initialised twice.
pub struct LibDdcutil {
    detected: Mutex<Detected>,
}

#[derive(Default)]
struct Detected {
    /// `Some` once `ddca_init2` ran: whether it succeeded.
    init: Option<Result<(), String>>,
    /// `(bus, dref)` from the last detection; valid until the next one.
    refs: Vec<(u32, DisplayRef)>,
}

struct DisplayRef(DDCA_Display_Ref);

// SAFETY: a display ref is an opaque pointer libddcutil owns, valid until
// the next redetect; libddcutil accepts it from any thread (report § 2:
// "a handle opened in one thread, written from another" works), and every
// use goes through `LibDdcutil::detected`'s lock.
unsafe impl Send for DisplayRef {}

static INSTANCE: OnceLock<Arc<LibDdcutil>> = OnceLock::new();

impl LibDdcutil {
    /// The one instance. Doesn't initialise libddcutil: the first `detect`
    /// does, as initialising detects displays (NF-1.4).
    pub fn get() -> Arc<LibDdcutil> {
        INSTANCE.get_or_init(|| Arc::new(LibDdcutil { detected: Mutex::default() })).clone()
    }

    /// libddcutil's version, e.g. `3.0.2`.
    pub fn version(&self) -> String {
        // SAFETY: returns a pointer to a static string, or NULL; callable
        // before init.
        unsafe { c_string(ffi::ddca_ddcutil_version_string()) }.unwrap_or_else(|| String::from("unknown"))
    }

    /// Runs `ddca_init2` the first time, `ddca_redetect_displays` after.
    fn init_or_redetect(detected: &mut Detected) -> Result<(), String> {
        match &detected.init {
            Some(Err(err)) => return Err(err.clone()),
            Some(Ok(())) => {
                detected.refs.clear();
                // SAFETY: no arguments; the refs it frees were just dropped
                // from `refs`, and the caller closed every handle.
                let status = unsafe { ffi::ddca_redetect_displays() };
                return check(status).map_err(|err| format!("cannot detect DDC/CI displays: {err}"));
            }
            None => {}
        }
        let mut msgs: *mut *mut c_char = ptr::null_mut();
        // SAFETY: `INIT_OPTIONS` is NUL-terminated and outlives the call;
        // `msgs` is a valid out pointer.
        let status = unsafe {
            ffi::ddca_init2(
                INIT_OPTIONS.as_ptr(),
                ffi::DDCA_SYSLOG_NEVER,
                ffi::DDCA_INIT_OPTIONS_DISABLE_CONFIG_FILE,
                &mut msgs,
            )
        };
        if !msgs.is_null() {
            // SAFETY: `msgs` is a NULL-terminated array of strings
            // libddcutil allocated with malloc; each string, then the
            // array, is freed once.
            unsafe {
                let mut msg = msgs;
                while !(*msg).is_null() {
                    tracing::debug!("libddcutil: {}", c_string(*msg).unwrap_or_default());
                    ffi::free((*msg).cast());
                    msg = msg.add(1);
                }
                ffi::free(msgs.cast());
            }
        }
        let result = check(status).map_err(|err| format!("cannot start libddcutil: {err}"));
        detected.init = Some(result.clone());
        result
    }

    /// Lists the displays of the last detection, invalid ones included.
    fn list(detected: &mut Detected) -> Result<Vec<DdcDisplay>, String> {
        let mut list: *mut ffi::DDCA_Display_Info_List = ptr::null_mut();
        // SAFETY: `list` is a valid out pointer.
        let status = unsafe { ffi::ddca_get_display_info_list2(true, &mut list) };
        check(status).map_err(|err| format!("cannot list DDC/CI displays: {err}"))?;
        if list.is_null() {
            return Ok(Vec::new());
        }
        // SAFETY: on success `list` points to a list of `ct` entries, freed
        // once below, after the last use of the entries.
        let infos = unsafe {
            let ct = usize::try_from((*list).ct).unwrap_or(0);
            std::slice::from_raw_parts(ptr::addr_of!((*list).info).cast::<ffi::DDCA_Display_Info>(), ct)
        };
        let mut displays = Vec::new();
        for info in infos {
            if info.path.io_mode != ffi::DDCA_IO_I2C {
                continue;
            }
            let Ok(bus) = u32::try_from(info.path.path) else { continue };
            displays.push(Self::describe(bus, info));
            detected.refs.push((bus, DisplayRef(info.dref)));
        }
        // SAFETY: allocated by `ddca_get_display_info_list2`, freed once;
        // `infos` isn't used after this.
        unsafe { ffi::ddca_free_display_info_list(list) };
        Ok(displays)
    }

    /// One display, with its brightness read through a short-lived handle.
    fn describe(bus: u32, info: &ffi::DDCA_Display_Info) -> DdcDisplay {
        let mut display = DdcDisplay {
            bus,
            model: c_field(&info.model_name),
            serial: c_field(&info.sn),
            edid_hash: edid::hash(&info.edid_bytes),
            connector: drm_connector(info.dref),
            usable: false,
            error: None,
            brightness: 0,
            max_brightness: 0,
        };
        // An invalid display (no DDC/CI, or asleep) isn't read: the read
        // would only retry for seconds.
        let read = if info.dispno < 0 {
            // SAFETY: `dref` comes from the list being read.
            let status = unsafe { ffi::ddca_validate_display_ref(info.dref, true) };
            Err(check(status).err().unwrap_or_else(|| DdcError::NoReply(String::from("listed as invalid"))).on_bus(bus))
        } else {
            open_ref(bus, info.dref).and_then(|mut handle| handle.read_brightness())
        };
        match read {
            Ok((current, max)) => {
                display.usable = true;
                display.brightness = current;
                display.max_brightness = max;
            }
            Err(err) => {
                if matches!(err, DdcError::Permission(_)) {
                    tracing::error!("/dev/i2c-{bus}: {err}");
                } else {
                    tracing::warn!("/dev/i2c-{bus} isn't usable: {err}");
                }
                display.error = Some(err.to_string());
            }
        }
        display
    }
}

impl DdcBackend for LibDdcutil {
    fn detect(&self) -> Vec<DdcDisplay> {
        let mut detected = self.detected.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let listed = Self::init_or_redetect(&mut detected).and_then(|()| Self::list(&mut detected));
        match listed {
            Ok(displays) => displays,
            Err(err) => {
                tracing::error!("{err}; see README, Monitor permissions");
                Vec::new()
            }
        }
    }

    fn open(&self, bus: u32) -> Result<Box<dyn DdcHandle>, DdcError> {
        let detected = self.detected.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some((_, dref)) = detected.refs.iter().find(|(b, _)| *b == bus) else {
            return Err(DdcError::NoReply(format!("no display on /dev/i2c-{bus}")));
        };
        Ok(Box::new(open_ref(bus, dref.0)?))
    }
}

/// An open display, closed on drop.
struct Handle {
    bus: u32,
    dh: DDCA_Display_Handle,
}

// SAFETY: libddcutil accepts a handle from a thread other than the one that
// opened it (report § 2), and `Handle` is never shared, only moved.
unsafe impl Send for Handle {}

fn open_ref(bus: u32, dref: DDCA_Display_Ref) -> Result<Handle, DdcError> {
    let mut dh: DDCA_Display_Handle = ptr::null_mut();
    // SAFETY: `dref` comes from the current detection (callers hold the
    // lock or are inside `list`); `dh` is a valid out pointer.
    let status = unsafe { ffi::ddca_open_display2(dref, false, &mut dh) };
    check(status).map_err(|err| err.on_bus(bus))?;
    Ok(Handle { bus, dh })
}

impl DdcHandle for Handle {
    fn read_brightness(&mut self) -> Result<(u16, u16), DdcError> {
        let mut value = ffi::DDCA_Non_Table_Vcp_Value::default();
        // SAFETY: `dh` is open until drop; `value` is a valid out pointer.
        let status = unsafe { ffi::ddca_get_non_table_vcp_value(self.dh, BRIGHTNESS, &mut value) };
        check(status).map_err(|err| err.on_bus(self.bus))?;
        Ok(brightness_of(value))
    }

    fn write_brightness(&mut self, value: u16) -> Result<(), DdcError> {
        let [hi, lo] = value.to_be_bytes();
        // SAFETY: plain calls; `dh` is open until drop. Verification is
        // per thread, so it's turned off in the thread that writes (D-2.3).
        let status = unsafe {
            ffi::ddca_enable_verify(false);
            ffi::ddca_set_non_table_vcp_value(self.dh, BRIGHTNESS, hi, lo)
        };
        check(status).map_err(|err| err.on_bus(self.bus))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: `dh` was opened by `open_ref` and is closed only here.
        let status = unsafe { ffi::ddca_close_display(self.dh) };
        if let Err(err) = check(status) {
            tracing::debug!("closing /dev/i2c-{}: {err}", self.bus);
        }
    }
}

/// The connector of `dref`, only when libddcutil found it by bus number.
fn drm_connector(dref: DDCA_Display_Ref) -> Option<String> {
    let mut info: *mut ffi::DDCA_Display_Info2 = ptr::null_mut();
    // SAFETY: `dref` comes from the current detection; `info` is a valid
    // out pointer.
    let status = unsafe { ffi::ddca_get_display_info2(dref, &mut info) };
    if status != ffi::DDCRC_OK || info.is_null() {
        return None;
    }
    // SAFETY: on success `info` points to a record freed once, after its
    // last use.
    unsafe {
        let connector = ((*info).drm_card_connector_found_by == ffi::DDCA_DRM_CONNECTOR_FOUND_BY_BUSNO)
            .then(|| c_field(&(*info).drm_card_connector))
            .and_then(|name| connector_from_drm(&name));
        ffi::ddca_free_display_info2(info);
        connector
    }
}

/// `Ok` for `DDCRC_OK`, otherwise the error with libddcutil's status name
/// and description.
fn check(status: DDCA_Status) -> Result<(), DdcError> {
    if status == ffi::DDCRC_OK {
        return Ok(());
    }
    // SAFETY: both return static strings, or NULL.
    let (name, desc) = unsafe { (c_string(ffi::ddca_rc_name(status)), c_string(ffi::ddca_rc_desc(status))) };
    let name = name.unwrap_or_else(|| format!("status {status}"));
    let reason = match desc {
        Some(desc) if !desc.is_empty() => format!("{name}: {desc}"),
        _ => name,
    };
    Err(error_for(status, reason))
}

impl DdcError {
    fn on_bus(self, bus: u32) -> DdcError {
        let on_bus = |reason: String| format!("/dev/i2c-{bus}: {reason}");
        match self {
            DdcError::Permission(reason) => DdcError::Permission(on_bus(reason)),
            DdcError::NoReply(reason) => DdcError::NoReply(on_bus(reason)),
            DdcError::Other(reason) => DdcError::Other(on_bus(reason)),
        }
    }
}

/// The kind of error a libddcutil status is.
fn error_for(status: DDCA_Status, reason: String) -> DdcError {
    match status {
        ffi::EACCES | ffi::EPERM => DdcError::Permission(reason),
        ffi::DDCRC_ARG
        | ffi::DDCRC_INVALID_OPERATION
        | ffi::DDCRC_UNIMPLEMENTED
        | ffi::DDCRC_UNINITIALIZED
        | ffi::DDCRC_INTERNAL_ERROR
        | ffi::DDCRC_ALREADY_OPEN
        | ffi::DDCRC_CONFIG_ERROR
        | ffi::DDCRC_QUIESCED => DdcError::Other(reason),
        _ => DdcError::NoReply(reason),
    }
}

/// `(current, max)` from a VCP value.
fn brightness_of(value: ffi::DDCA_Non_Table_Vcp_Value) -> (u16, u16) {
    (u16::from_be_bytes([value.sh, value.sl]), u16::from_be_bytes([value.mh, value.ml]))
}

/// A fixed-size C text field, up to its first NUL.
fn c_field(field: &[c_char]) -> String {
    let bytes: Vec<u8> = field.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// A C string, or `None` for NULL.
///
/// # Safety
///
/// `ptr` is NULL or points to a NUL-terminated string.
unsafe fn c_string(ptr: *const c_char) -> Option<String> {
    // SAFETY: the caller's promise.
    (!ptr.is_null()).then(|| unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_errors() {
        assert!(matches!(error_for(ffi::EACCES, String::from("EACCES")), DdcError::Permission(_)));
        assert!(matches!(error_for(ffi::EPERM, String::from("EPERM")), DdcError::Permission(_)));
    }

    #[test]
    fn library_errors_are_other() {
        for status in [ffi::DDCRC_ARG, ffi::DDCRC_UNINITIALIZED, ffi::DDCRC_INTERNAL_ERROR, ffi::DDCRC_ALREADY_OPEN] {
            assert!(matches!(error_for(status, String::new()), DdcError::Other(_)), "{status}");
        }
    }

    #[test]
    fn display_errors_are_no_reply() {
        let disconnected = -3029;
        let retries = -3007;
        for status in [disconnected, retries, -5 /* EIO */] {
            assert!(matches!(error_for(status, String::new()), DdcError::NoReply(_)), "{status}");
        }
        assert_eq!(error_for(retries, String::from("DDCRC_RETRIES")), DdcError::NoReply(String::from("DDCRC_RETRIES")));
    }

    #[test]
    fn brightness_from_vcp_value() {
        let value = ffi::DDCA_Non_Table_Vcp_Value { mh: 0, ml: 100, sh: 0, sl: 40 };
        assert_eq!(brightness_of(value), (40, 100));
        let value = ffi::DDCA_Non_Table_Vcp_Value { mh: 1, ml: 0, sh: 1, sl: 2 };
        assert_eq!(brightness_of(value), (258, 256));
    }

    #[test]
    fn c_field_stops_at_nul_or_end() {
        let field = |s: &[u8]| s.iter().map(|&b| b as c_char).collect::<Vec<_>>();
        assert_eq!(c_field(&field(b"S2741LM\0\0\0")), "S2741LM");
        assert_eq!(c_field(&field(b"ABCD")), "ABCD");
        assert_eq!(c_field(&field(b"\0x")), "");
    }

    #[test]
    fn version_is_known() {
        assert!(LibDdcutil::get().version().starts_with('3'));
    }
}
