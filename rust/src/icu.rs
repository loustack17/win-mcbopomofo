//! Safe wrappers for ICU date and transliteration functions. The library that
//! ships with Windows is used so that localized names and formats match the rest
//! of Windows.

use std::ffi::{CStr, c_char, c_void};
use std::ptr::{self, NonNull};

mod sys {
    use super::{c_char, c_void};

    #[cfg_attr(windows, link(name = "icuin"))]
    unsafe extern "C" {
        pub fn ucal_getNow() -> f64;
        #[cfg(test)]
        pub fn ucal_setDefaultTimeZone(zone: *const u16, status: *mut i32);
        pub fn ucal_open(
            zone: *const u16,
            zone_length: i32,
            locale: *const c_char,
            kind: i32,
            status: *mut i32,
        ) -> *mut c_void;
        pub fn ucal_close(calendar: *mut c_void);
        pub fn ucal_setMillis(calendar: *mut c_void, millis: f64, status: *mut i32);
        pub fn ucal_getMillis(calendar: *const c_void, status: *mut i32) -> f64;
        pub fn ucal_add(calendar: *mut c_void, field: i32, amount: i32, status: *mut i32);
        pub fn ucal_get(calendar: *const c_void, field: i32, status: *mut i32) -> i32;
        pub fn ucal_getTimeZoneDisplayName(
            calendar: *const c_void,
            kind: i32,
            locale: *const c_char,
            result: *mut u16,
            result_length: i32,
            status: *mut i32,
        ) -> i32;
        pub fn udat_open(
            time_style: i32,
            date_style: i32,
            locale: *const c_char,
            zone: *const u16,
            zone_length: i32,
            pattern: *const u16,
            pattern_length: i32,
            status: *mut i32,
        ) -> *mut c_void;
        pub fn udat_close(format: *mut c_void);
        pub fn udat_format(
            format: *const c_void,
            millis: f64,
            result: *mut u16,
            result_length: i32,
            position: *mut c_void,
            status: *mut i32,
        ) -> i32;
        pub fn utrans_openU(
            id: *const u16,
            id_length: i32,
            direction: i32,
            rules: *const u16,
            rules_length: i32,
            parse_error: *mut c_void,
            status: *mut i32,
        ) -> *mut c_void;
        pub fn utrans_close(transliterator: *mut c_void);
        pub fn utrans_transUChars(
            transliterator: *const c_void,
            text: *mut u16,
            text_length: *mut i32,
            text_capacity: i32,
            start: i32,
            limit: *mut i32,
            status: *mut i32,
        );
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Timestamp(f64); // milliseconds since the Unix epoch

impl Timestamp {
    #[cfg(test)]
    pub const fn from_millis(millis: f64) -> Self {
        Self(millis)
    }

    pub fn now() -> Self {
        // SAFETY: The function has no preconditions.
        Self(unsafe { sys::ucal_getNow() })
    }

    pub const fn seconds(self) -> f64 {
        self.0 / 1000.0
    }
}

/// Keeps tests independent of the host's time zone.
#[cfg(test)]
pub fn set_default_zone_to_utc() {
    const UTC: [u16; 4] = [b'U' as u16, b'T' as u16, b'C' as u16, 0];
    let mut status = 0;
    // SAFETY: The zone is NUL-terminated UTF-16 and `status` holds no earlier error.
    unsafe { sys::ucal_setDefaultTimeZone(UTC.as_ptr(), &raw mut status) };
    assert!(status <= 0, "ICU error {status}");
}

/// `UCalendarType`
#[derive(Clone, Copy, Debug)]
#[repr(i32)]
pub enum CalendarKind {
    OfLocale = 0,
    Gregorian = 1,
}

/// `UCalendarDateFields`
#[derive(Clone, Copy, Debug)]
#[repr(i32)]
pub enum CalendarField {
    Year = 1,
    Date = 5,
}

/// `UCalendarDisplayNameType`
#[derive(Clone, Copy, Debug)]
#[repr(i32)]
pub enum ZoneNameStyle {
    Standard = 0,
    ShortStandard = 1,
}

/// `UDateFormatStyle`
#[derive(Clone, Copy, Debug)]
#[repr(i32)]
pub enum DateTimeStyle {
    None = -1,
    Medium = 2,
    Short = 3,
}

/// `UDAT_PATTERN`
const PATTERN_STYLE: i32 = -2;

/// `UTRANS_FORWARD`
const FORWARD: i32 = 0;

/// The longest transliteration in UTF-16 units, input included.
const TRANSLITERATION_CAPACITY: usize = 256;

/// ICU reports errors as positive status values and warnings as negative ones.
fn checked_call<T>(icu_call: impl FnOnce(&mut i32) -> T) -> Option<T> {
    let mut status = 0;
    let result = icu_call(&mut status);
    (status <= 0).then_some(result)
}

fn read_utf16(icu_write: impl FnOnce(*mut u16, i32, &mut i32) -> i32) -> Option<String> {
    let mut buffer = [0; 256];
    let capacity = i32::try_from(buffer.len()).ok()?;
    let length = checked_call(|status| icu_write(buffer.as_mut_ptr(), capacity, status))?;
    let text = buffer.get(..usize::try_from(length).ok()?)?;
    Some(String::from_utf16_lossy(text))
}

#[derive(Debug)]
pub struct Calendar(NonNull<c_void>);

impl Calendar {
    pub fn at(time: Timestamp, locale: &CStr, kind: CalendarKind) -> Option<Self> {
        // The handle is wrapped before the status is checked, so that it is
        // closed on failure.
        let calendar = checked_call(|status| {
            // SAFETY: A null zone selects the default one; `locale` is a C string.
            let handle =
                unsafe { sys::ucal_open(ptr::null(), -1, locale.as_ptr(), kind as i32, status) };
            NonNull::new(handle).map(Self)
        })??;
        // SAFETY: The handle is open.
        checked_call(|status| unsafe {
            sys::ucal_setMillis(calendar.0.as_ptr(), time.0, status);
        })?;
        Some(calendar)
    }

    pub fn add(&mut self, field: CalendarField, amount: i32) -> Option<()> {
        // SAFETY: The handle is open.
        checked_call(|status| unsafe {
            sys::ucal_add(self.0.as_ptr(), field as i32, amount, status);
        })
    }

    pub fn get(&self, field: CalendarField) -> Option<i32> {
        // SAFETY: The handle is open.
        checked_call(|status| unsafe { sys::ucal_get(self.0.as_ptr(), field as i32, status) })
    }

    pub fn zone_name(&self, style: ZoneNameStyle, locale: &CStr) -> Option<String> {
        read_utf16(|buffer, capacity, status| {
            // SAFETY: The handle is open and the buffer has the given length.
            unsafe {
                sys::ucal_getTimeZoneDisplayName(
                    self.0.as_ptr(),
                    style as i32,
                    locale.as_ptr(),
                    buffer,
                    capacity,
                    status,
                )
            }
        })
    }

    fn timestamp(&self) -> Option<Timestamp> {
        // SAFETY: The handle is open.
        let millis = checked_call(|status| unsafe { sys::ucal_getMillis(self.0.as_ptr(), status) });
        millis.map(Timestamp)
    }
}

impl Drop for Calendar {
    fn drop(&mut self) {
        // SAFETY: The handle is open and not used afterwards.
        unsafe { sys::ucal_close(self.0.as_ptr()) };
    }
}

#[derive(Debug)]
pub struct DateFormat(NonNull<c_void>);

impl DateFormat {
    pub fn with_styles(locale: &CStr, date: DateTimeStyle, time: DateTimeStyle) -> Option<Self> {
        Self::open(locale, date as i32, time as i32, &[])
    }

    pub fn with_pattern(locale: &CStr, pattern: &str) -> Option<Self> {
        let pattern: Vec<u16> = pattern.encode_utf16().collect();
        Self::open(locale, PATTERN_STYLE, PATTERN_STYLE, &pattern)
    }

    fn open(locale: &CStr, date_style: i32, time_style: i32, pattern: &[u16]) -> Option<Self> {
        let pattern_length = i32::try_from(pattern.len()).ok()?;
        checked_call(|status| {
            // SAFETY: A null zone selects the default one, `locale` is a C
            // string, and the pattern is only read for the given length.
            let handle = unsafe {
                sys::udat_open(
                    time_style,
                    date_style,
                    locale.as_ptr(),
                    ptr::null(),
                    -1,
                    pattern.as_ptr(),
                    pattern_length,
                    status,
                )
            };
            NonNull::new(handle).map(Self)
        })?
    }

    pub fn format(&self, calendar: &Calendar) -> Option<String> {
        let time = calendar.timestamp()?;
        read_utf16(|buffer, capacity, status| {
            // SAFETY: The handle is open, the buffer has the given length and
            // the field position is optional.
            unsafe {
                sys::udat_format(
                    self.0.as_ptr(),
                    time.0,
                    buffer,
                    capacity,
                    ptr::null_mut(),
                    status,
                )
            }
        })
    }
}

impl Drop for DateFormat {
    fn drop(&mut self) {
        // SAFETY: The handle is open and not used afterwards.
        unsafe { sys::udat_close(self.0.as_ptr()) };
    }
}

#[derive(Debug)]
pub struct Transliterator(NonNull<c_void>);

impl Transliterator {
    pub fn open(id: &str) -> Option<Self> {
        let id: Vec<u16> = id.encode_utf16().collect();
        let id_length = i32::try_from(id.len()).ok()?;
        checked_call(|status| {
            // SAFETY: The id is only read for the given length. A system
            // transform takes no rules, and the parse error is optional.
            let handle = unsafe {
                sys::utrans_openU(
                    id.as_ptr(),
                    id_length,
                    FORWARD,
                    ptr::null(),
                    0,
                    ptr::null_mut(),
                    status,
                )
            };
            NonNull::new(handle).map(Self)
        })?
    }

    /// Returns nothing when the text or its transliteration is too long.
    pub fn transliterate(&self, text: &str) -> Option<String> {
        let mut buffer: Vec<u16> = text.encode_utf16().collect();
        if buffer.len() > TRANSLITERATION_CAPACITY {
            return None;
        }
        let mut length = i32::try_from(buffer.len()).ok()?;
        let capacity = i32::try_from(TRANSLITERATION_CAPACITY).ok()?;
        buffer.resize(TRANSLITERATION_CAPACITY, 0);
        let mut limit = length;
        checked_call(|status| {
            // SAFETY: The handle is open, the buffer has the given capacity,
            // and the text and the range to change lie within it.
            unsafe {
                sys::utrans_transUChars(
                    self.0.as_ptr(),
                    buffer.as_mut_ptr(),
                    &raw mut length,
                    capacity,
                    0,
                    &raw mut limit,
                    status,
                );
            }
        })?;
        String::from_utf16(buffer.get(..usize::try_from(length).ok()?)?).ok()
    }
}

impl Drop for Transliterator {
    fn drop(&mut self) {
        // SAFETY: The handle is open and not used afterwards.
        unsafe { sys::utrans_close(self.0.as_ptr()) };
    }
}
