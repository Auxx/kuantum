//! The libddcutil 3.0 calls Kuantum makes, declared by hand (D-2.2) from
//! `ddcutil_types.h`, `ddcutil_status_codes.h` and `ddcutil_c_api.h`
//! (`docs/prototype/technical-checks.md` § 2). Linked by `build.rs`.
//! Nothing but declarations lives here.

#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_int, c_void};

pub type DDCA_Status = c_int;
pub type DDCA_Display_Ref = *mut c_void;
pub type DDCA_Display_Handle = *mut c_void;
pub type DDCA_Vcp_Feature_Code = u8;

pub type DDCA_Syslog_Level = c_int;
pub const DDCA_SYSLOG_NEVER: DDCA_Syslog_Level = 0;

pub type DDCA_Init_Options = c_int;
pub const DDCA_INIT_OPTIONS_DISABLE_CONFIG_FILE: DDCA_Init_Options = 1;

/// `DDCA_IO_Mode`: the display is on an I²C bus.
pub const DDCA_IO_I2C: c_int = 0;

/// `DDCA_Drm_Connector_Found_By`: libddcutil linked the bus to its DRM
/// connector through sysfs.
pub const DDCA_DRM_CONNECTOR_FOUND_BY_BUSNO: c_int = 1;

pub const DDCRC_OK: DDCA_Status = 0;
const RCRANGE_DDC_START: DDCA_Status = 3000;
pub const DDCRC_ARG: DDCA_Status = -(RCRANGE_DDC_START + 13);
pub const DDCRC_INVALID_OPERATION: DDCA_Status = -(RCRANGE_DDC_START + 14);
pub const DDCRC_UNIMPLEMENTED: DDCA_Status = -(RCRANGE_DDC_START + 15);
pub const DDCRC_UNINITIALIZED: DDCA_Status = -(RCRANGE_DDC_START + 16);
pub const DDCRC_INTERNAL_ERROR: DDCA_Status = -(RCRANGE_DDC_START + 21);
/// The display is open in another thread (without `wait`).
pub const DDCRC_LOCKED: DDCA_Status = -(RCRANGE_DDC_START + 25);
pub const DDCRC_ALREADY_OPEN: DDCA_Status = -(RCRANGE_DDC_START + 26);
pub const DDCRC_CONFIG_ERROR: DDCA_Status = -(RCRANGE_DDC_START + 28);
pub const DDCRC_QUIESCED: DDCA_Status = -(RCRANGE_DDC_START + 32);
/// Negative errno values libddcutil passes through.
pub const EPERM: DDCA_Status = -1;
pub const EACCES: DDCA_Status = -13;

pub const DDCA_EDID_MFG_ID_FIELD_SIZE: usize = 4;
pub const DDCA_EDID_MODEL_NAME_FIELD_SIZE: usize = 14;
pub const DDCA_EDID_SN_ASCII_FIELD_SIZE: usize = 14;
pub const DDCA_DRM_CONNECTOR_FIELD_SIZE: usize = 32;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DDCA_IO_Path {
    pub io_mode: c_int,
    /// `union { i2c_busno; hiddev_devno }`
    pub path: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DDCA_MCCS_Version_Spec {
    pub major: u8,
    pub minor: u8,
}

#[repr(C)]
pub struct DDCA_Display_Info {
    pub marker: [c_char; 4],
    /// −1 for a display without DDC/CI.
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
    /// `card1-DP-2`
    pub drm_card_connector: [c_char; DDCA_DRM_CONNECTOR_FIELD_SIZE],
    pub drm_card_connector_found_by: c_int,
    /// −1 if undefined in sysfs.
    pub drm_connector_id: i16,
    pub unused: [*mut c_void; 8],
}

#[repr(C)]
pub struct DDCA_Display_Info_List {
    pub ct: c_int,
    pub info: [DDCA_Display_Info; 0],
}

/// `max = mh << 8 | ml`, `current = sh << 8 | sl`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DDCA_Non_Table_Vcp_Value {
    pub mh: u8,
    pub ml: u8,
    pub sh: u8,
    pub sl: u8,
}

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

    /// Per thread.
    pub fn ddca_enable_verify(onoff: bool) -> bool;

    pub fn ddca_get_display_info_list2(
        include_invalid_displays: bool,
        dlist_loc: *mut *mut DDCA_Display_Info_List,
    ) -> DDCA_Status;
    pub fn ddca_free_display_info_list(dlist: *mut DDCA_Display_Info_List);
    pub fn ddca_get_display_info2(dref: DDCA_Display_Ref, dinfo_loc: *mut *mut DDCA_Display_Info2) -> DDCA_Status;
    pub fn ddca_free_display_info2(info_rec: *mut DDCA_Display_Info2);
    pub fn ddca_validate_display_ref(dref: DDCA_Display_Ref, require_not_asleep: bool) -> DDCA_Status;
    /// Closes every open display and frees every display ref.
    pub fn ddca_redetect_displays() -> DDCA_Status;

    pub fn ddca_open_display2(dref: DDCA_Display_Ref, wait: bool, dh_loc: *mut DDCA_Display_Handle) -> DDCA_Status;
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

    /// The C library's `free`, for `ddca_init2`'s messages.
    pub fn free(ptr: *mut c_void);
}
