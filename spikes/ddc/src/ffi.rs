//! Hand-written FFI over the few libddcutil 3.0.2 calls Kuantum needs.
//! Types copied from `/usr/include/ddcutil_types.h`, functions from
//! `/usr/include/ddcutil_c_api.h` (libddcutil-devel 3.0.2).

#![allow(non_camel_case_types, dead_code)]

use std::ffi::{CStr, c_char, c_int, c_void};

pub type DDCA_Status = c_int;
pub type DDCA_Display_Ref = *mut c_void;
pub type DDCA_Display_Handle = *mut c_void;
pub type DDCA_Vcp_Feature_Code = u8;

// enum DDCA_Syslog_Level (int)
pub type DDCA_Syslog_Level = c_int;
pub const DDCA_SYSLOG_NOT_SET: DDCA_Syslog_Level = -1;
pub const DDCA_SYSLOG_NEVER: DDCA_Syslog_Level = 0;
pub const DDCA_SYSLOG_ERROR: DDCA_Syslog_Level = 3;
pub const DDCA_SYSLOG_WARNING: DDCA_Syslog_Level = 6;

// enum DDCA_Init_Options (bit flags)
pub type DDCA_Init_Options = c_int;
pub const DDCA_INIT_OPTIONS_NONE: DDCA_Init_Options = 0;
pub const DDCA_INIT_OPTIONS_DISABLE_CONFIG_FILE: DDCA_Init_Options = 1;
pub const DDCA_INIT_OPTIONS_CLIENT_OPENED_SYSLOG: DDCA_Init_Options = 2;
pub const DDCA_INIT_OPTIONS_ENABLE_INIT_MSGS: DDCA_Init_Options = 4;

// enum DDCA_IO_Mode
pub const DDCA_IO_I2C: c_int = 0;
pub const DDCA_IO_USB: c_int = 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DDCA_IO_Path {
    pub io_mode: c_int,
    /// union { i2c_busno; hiddev_devno }
    pub path: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DDCA_MCCS_Version_Spec {
    pub major: u8,
    pub minor: u8,
}

pub const DDCA_EDID_MFG_ID_FIELD_SIZE: usize = 4;
pub const DDCA_EDID_MODEL_NAME_FIELD_SIZE: usize = 14;
pub const DDCA_EDID_SN_ASCII_FIELD_SIZE: usize = 14;
pub const DDCA_DRM_CONNECTOR_FIELD_SIZE: usize = 32;

#[repr(C)]
pub struct DDCA_Display_Info {
    pub marker: [c_char; 4],
    /// ddcutil's display number; -1 for a display that doesn't support DDC/CI.
    pub dispno: c_int,
    pub path: DDCA_IO_Path,
    pub usb_bus: c_int,
    pub usb_device: c_int,
    pub mfg_id: [c_char; DDCA_EDID_MFG_ID_FIELD_SIZE],
    pub model_name: [c_char; DDCA_EDID_MODEL_NAME_FIELD_SIZE],
    pub sn: [c_char; DDCA_EDID_SN_ASCII_FIELD_SIZE],
    pub product_code: u16,
    pub edid_bytes: [u8; 128],
    pub vcp_version: DDCA_MCCS_Version_Spec,
    pub dref: DDCA_Display_Ref,
}

/// enum DDCA_Drm_Connector_Found_By
pub type DDCA_Drm_Connector_Found_By = c_int;

#[repr(C)]
pub struct DDCA_Display_Info2 {
    pub marker: [c_char; 4],
    pub dispno: c_int,
    pub path: DDCA_IO_Path,
    pub usb_bus: c_int,
    pub usb_device: c_int,
    pub mfg_id: [c_char; DDCA_EDID_MFG_ID_FIELD_SIZE],
    pub model_name: [c_char; DDCA_EDID_MODEL_NAME_FIELD_SIZE],
    pub sn: [c_char; DDCA_EDID_SN_ASCII_FIELD_SIZE],
    pub product_code: u16,
    pub edid_bytes: [u8; 128],
    pub vcp_version: DDCA_MCCS_Version_Spec,
    pub dref: DDCA_Display_Ref,
    pub drm_card_connector: [c_char; DDCA_DRM_CONNECTOR_FIELD_SIZE],
    pub drm_card_connector_found_by: DDCA_Drm_Connector_Found_By,
    /// -1 if undefined in sysfs
    pub drm_connector_id: i16,
    pub unused: [*mut c_void; 8],
}

#[repr(C)]
pub struct DDCA_Display_Info_List {
    pub ct: c_int,
    pub info: [DDCA_Display_Info; 0],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DDCA_Non_Table_Vcp_Value {
    pub mh: u8,
    pub ml: u8,
    pub sh: u8,
    pub sl: u8,
}

#[link(name = "ddcutil")]
unsafe extern "C" {
    pub fn ddca_ddcutil_version_string() -> *const c_char;
    pub fn ddca_init2(
        libopts: *const c_char,
        syslog_level: DDCA_Syslog_Level,
        opts: DDCA_Init_Options,
        infomsg_loc: *mut *mut *mut c_char,
    ) -> DDCA_Status;
    pub fn ddca_rc_name(status_code: DDCA_Status) -> *const c_char;
    pub fn ddca_rc_desc(status_code: DDCA_Status) -> *const c_char;

    pub fn ddca_enable_verify(onoff: bool) -> bool;
    pub fn ddca_is_verify_enabled() -> bool;

    pub fn ddca_get_display_info_list2(
        include_invalid_displays: bool,
        dlist_loc: *mut *mut DDCA_Display_Info_List,
    ) -> DDCA_Status;
    pub fn ddca_free_display_info_list(dlist: *mut DDCA_Display_Info_List);
    pub fn ddca_get_display_info2(
        dref: DDCA_Display_Ref,
        dinfo_loc: *mut *mut DDCA_Display_Info2,
    ) -> DDCA_Status;
    pub fn ddca_free_display_info2(info_rec: *mut DDCA_Display_Info2);
    pub fn ddca_validate_display_ref(dref: DDCA_Display_Ref, require_not_asleep: bool)
    -> DDCA_Status;
    pub fn ddca_redetect_displays() -> DDCA_Status;

    pub fn ddca_open_display2(
        dref: DDCA_Display_Ref,
        wait: bool,
        dh_loc: *mut DDCA_Display_Handle,
    ) -> DDCA_Status;
    pub fn ddca_close_display(dh: DDCA_Display_Handle) -> DDCA_Status;

    pub fn ddca_get_non_table_vcp_value(
        dh: DDCA_Display_Handle,
        feature_code: DDCA_Vcp_Feature_Code,
        valrec: *mut DDCA_Non_Table_Vcp_Value,
    ) -> DDCA_Status;
    pub fn ddca_set_non_table_vcp_value(
        dh: DDCA_Display_Handle,
        feature_code: DDCA_Vcp_Feature_Code,
        hi_byte: u8,
        lo_byte: u8,
    ) -> DDCA_Status;
}

/// `ddca_rc_name` as a Rust string, e.g. `DDCRC_INVALID_DISPLAY`.
pub fn rc_name(rc: DDCA_Status) -> String {
    let p = unsafe { ddca_rc_name(rc) };
    if p.is_null() {
        format!("rc {rc}")
    } else {
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}

pub fn c_field(bytes: &[c_char]) -> String {
    let b: Vec<u8> = bytes.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
    String::from_utf8_lossy(&b).into_owned()
}
