//! Safe wrappers for the few date functions used from the ICU library that
//! ships with Windows. Using the system library keeps localized names and
//! formats identical to the rest of Windows.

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
    }
}

/// A moment as ICU counts it: milliseconds since the Unix epoch.
#[derive(Clone, Copy, Debug)]
pub struct Timestamp(f64);

impl Timestamp {
    #[cfg(test)]
    pub const fn from_millis(millis: f64) -> Self {
        Self(millis)
    }

    pub fn now() -> Self {
        // SAFETY: The function has no preconditions.
        Self(unsafe { sys::ucal_getNow() })
    }
}

/// Makes UTC the zone of calendars opened without one, so that tests do not
/// depend on the host.
#[cfg(test)]
pub fn set_default_zone_to_utc() {
    const UTC: [u16; 4] = [b'U' as u16, b'T' as u16, b'C' as u16, 0];
    let mut status = 0;
    // SAFETY: The zone is NUL-terminated UTF-16 and `status` is a valid error
    // code that reports no earlier failure.
    unsafe { sys::ucal_setDefaultTimeZone(UTC.as_ptr(), &raw mut status) };
    assert!(status <= 0, "ICU error {status}");
}

/// `UCalendarType`
#[derive(Clone, Copy, Debug)]
#[repr(i32)]
pub enum CalendarKind {
    /// The calendar named by the locale.
    Default = 0,
    Gregorian = 1,
}

/// `UCalendarDateFields`
#[derive(Clone, Copy, Debug)]
#[repr(i32)]
pub enum Field {
    Year = 1,
    Date = 5,
}

/// `UCalendarDisplayNameType`
#[derive(Clone, Copy, Debug)]
#[repr(i32)]
pub enum ZoneName {
    Standard = 0,
    ShortStandard = 1,
}

/// `UDateFormatStyle`
#[derive(Clone, Copy, Debug)]
#[repr(i32)]
pub enum Style {
    None = -1,
    Medium = 2,
    Short = 3,
}

const STYLE_PATTERN: i32 = -2;

/// Runs one ICU call and discards its result if it reports an error. ICU
/// reports warnings as negative values and errors as positive values.
fn call<T>(function: impl FnOnce(&mut i32) -> T) -> Option<T> {
    let mut status = 0;
    let result = function(&mut status);
    (status <= 0).then_some(result)
}

/// Reads the UTF-16 text that `function` writes into a buffer of the given
/// length.
fn read_text(function: impl FnOnce(*mut u16, i32, &mut i32) -> i32) -> Option<String> {
    let mut buffer = [0; 256];
    let capacity = i32::try_from(buffer.len()).ok()?;
    let length = call(|status| function(buffer.as_mut_ptr(), capacity, status))?;
    let text = buffer.get(..usize::try_from(length).ok()?)?;
    Some(String::from_utf16_lossy(text))
}

/// A calendar in the local time zone.
#[derive(Debug)]
pub struct Calendar(NonNull<c_void>);

impl Calendar {
    pub fn at(time: Timestamp, locale: &CStr, kind: CalendarKind) -> Option<Self> {
        // The handle is wrapped before the status is checked, so that it is
        // closed on failure.
        let calendar = call(|status| {
            // SAFETY: A null zone selects the default one; `locale` is a C
            // string.
            let handle =
                unsafe { sys::ucal_open(ptr::null(), -1, locale.as_ptr(), kind as i32, status) };
            NonNull::new(handle).map(Self)
        })??;
        // SAFETY: The handle is open.
        call(|status| unsafe { sys::ucal_setMillis(calendar.0.as_ptr(), time.0, status) })?;
        Some(calendar)
    }

    pub fn add(&mut self, field: Field, amount: i32) -> Option<()> {
        // SAFETY: The handle is open.
        call(|status| unsafe { sys::ucal_add(self.0.as_ptr(), field as i32, amount, status) })
    }

    pub fn get(&self, field: Field) -> Option<i32> {
        // SAFETY: The handle is open.
        call(|status| unsafe { sys::ucal_get(self.0.as_ptr(), field as i32, status) })
    }

    pub fn zone_name(&self, kind: ZoneName, locale: &CStr) -> Option<String> {
        read_text(|buffer, capacity, status| {
            // SAFETY: The handle is open and the buffer has the given length.
            unsafe {
                sys::ucal_getTimeZoneDisplayName(
                    self.0.as_ptr(),
                    kind as i32,
                    locale.as_ptr(),
                    buffer,
                    capacity,
                    status,
                )
            }
        })
    }

    fn time(&self) -> Option<Timestamp> {
        // SAFETY: The handle is open.
        call(|status| unsafe { sys::ucal_getMillis(self.0.as_ptr(), status) }).map(Timestamp)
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
    pub fn with_styles(locale: &CStr, date: Style, time: Style) -> Option<Self> {
        Self::open(locale, date as i32, time as i32, &[])
    }

    pub fn with_pattern(locale: &CStr, pattern: &str) -> Option<Self> {
        let pattern: Vec<u16> = pattern.encode_utf16().collect();
        Self::open(locale, STYLE_PATTERN, STYLE_PATTERN, &pattern)
    }

    fn open(locale: &CStr, date: i32, time: i32, pattern: &[u16]) -> Option<Self> {
        let pattern_length = i32::try_from(pattern.len()).ok()?;
        call(|status| {
            // SAFETY: A null zone selects the default one, `locale` is a C
            // string, and the pattern is only read for the given length.
            let handle = unsafe {
                sys::udat_open(
                    time,
                    date,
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
        let time = calendar.time()?;
        read_text(|buffer, capacity, status| {
            // SAFETY: The handle is open and the buffer has the given length.
            // The field position is optional.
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
