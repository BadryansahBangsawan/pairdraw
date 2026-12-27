//! The host's time zone on Windows, which has no TZif files: the ICU that comes with the system knows the zones by the
//! same names, and JS engines ask ICU too.

use std::ffi::{c_char, c_void};

const GREGORIAN: i32 = 1;
const ZONE_OFFSET: i32 = 15;
const DST_OFFSET: i32 = 16;

#[link(name = "icu", kind = "raw-dylib")]
unsafe extern "C" {
    fn ucal_open(
        zone: *const u16,
        length: i32,
        locale: *const c_char,
        kind: i32,
        status: *mut i32,
    ) -> *mut c_void;
    fn ucal_setMillis(calendar: *mut c_void, time: f64, status: *mut i32);
    fn ucal_get(calendar: *const c_void, field: i32, status: *mut i32) -> i32;
    fn ucal_close(calendar: *mut c_void);
}

/// The zone's offset in seconds east of UTC at `time` and its standard offset: the zone `TZ` names, else the system's.
pub fn offsets_seconds(time: f64) -> Option<(i64, i64)> {
    let named: Vec<u16> = std::env::var("TZ")
        .unwrap_or_default()
        .encode_utf16()
        .collect();
    let zone = if named.is_empty() {
        std::ptr::null()
    } else {
        named.as_ptr()
    };
    let length = i32::try_from(named.len()).ok()?;
    // ICU does nothing once the status holds an error, which is a number above zero.
    let mut status = 0;
    // SAFETY: the name outlives the calls, and the calendar is closed once, after its last use. No calendar comes back
    // with an error.
    unsafe {
        let calendar = ucal_open(zone, length, c"en_US".as_ptr(), GREGORIAN, &mut status);
        if status > 0 || calendar.is_null() {
            return None;
        }
        ucal_setMillis(calendar, time, &mut status);
        let standard = ucal_get(calendar, ZONE_OFFSET, &mut status);
        let summer = ucal_get(calendar, DST_OFFSET, &mut status);
        ucal_close(calendar);
        (status <= 0).then(|| {
            let standard = i64::from(standard) / 1000;
            (standard + i64::from(summer) / 1000, standard)
        })
    }
}
