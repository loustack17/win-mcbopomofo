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

const BUFFER_LENGTH: usize = 256;

/// `UCalendarType`
#[derive(Clone, Copy)]
#[repr(i32)]
pub enum CalendarKind {
    /// The calendar named by the locale.
    Default = 0,
    Gregorian = 1,
}

/// `UCalendarDateFields`
#[derive(Clone, Copy)]
#[repr(i32)]
pub enum Field {
    Year = 1,
    Date = 5,
}

/// `UCalendarDisplayNameType`
#[derive(Clone, Copy)]
#[repr(i32)]
pub enum ZoneName {
    Standard = 0,
    ShortStandard = 1,
}

/// `UDateFormatStyle`
#[derive(Clone, Copy)]
#[repr(i32)]
pub enum Style {
    None = -1,
    Medium = 2,
    Short = 3,
}

const STYLE_PATTERN: i32 = -2;

/// ICU reports warnings as negative values and errors as positive values.
fn check(status: i32) -> Option<()> {
    (status <= 0).then_some(())
}

fn to_string(buffer: &[u16], length: i32, status: i32) -> Option<String> {
    check(status)?;
    let text = buffer.get(..usize::try_from(length).ok()?)?;
    Some(String::from_utf16_lossy(text))
}

/// A calendar in the local time zone.
pub struct Calendar(NonNull<c_void>);

impl Calendar {
    pub fn now(locale: &CStr, kind: CalendarKind) -> Option<Self> {
        let mut status = 0;
        // SAFETY: A null zone selects the default one; `locale` is a C string.
        let calendar =
            unsafe { sys::ucal_open(ptr::null(), -1, locale.as_ptr(), kind as i32, &mut status) };
        let calendar = Self(NonNull::new(calendar)?);
        check(status)?;
        // SAFETY: The handle is open.
        unsafe { sys::ucal_setMillis(calendar.0.as_ptr(), sys::ucal_getNow(), &mut status) };
        check(status)?;
        Some(calendar)
    }

    pub fn add(&mut self, field: Field, amount: i32) -> Option<()> {
        let mut status = 0;
        // SAFETY: The handle is open.
        unsafe { sys::ucal_add(self.0.as_ptr(), field as i32, amount, &mut status) };
        check(status)
    }

    pub fn get(&self, field: Field) -> Option<i32> {
        let mut status = 0;
        // SAFETY: The handle is open.
        let value = unsafe { sys::ucal_get(self.0.as_ptr(), field as i32, &mut status) };
        check(status)?;
        Some(value)
    }

    pub fn zone_name(&self, kind: ZoneName, locale: &CStr) -> Option<String> {
        let mut status = 0;
        let mut buffer = [0; BUFFER_LENGTH];
        // SAFETY: The handle is open and the buffer has the given length.
        let length = unsafe {
            sys::ucal_getTimeZoneDisplayName(
                self.0.as_ptr(),
                kind as i32,
                locale.as_ptr(),
                buffer.as_mut_ptr(),
                BUFFER_LENGTH as i32,
                &mut status,
            )
        };
        to_string(&buffer, length, status)
    }

    fn millis(&self) -> Option<f64> {
        let mut status = 0;
        // SAFETY: The handle is open.
        let millis = unsafe { sys::ucal_getMillis(self.0.as_ptr(), &mut status) };
        check(status)?;
        Some(millis)
    }
}

impl Drop for Calendar {
    fn drop(&mut self) {
        // SAFETY: The handle is open and not used afterwards.
        unsafe { sys::ucal_close(self.0.as_ptr()) };
    }
}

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
        let mut status = 0;
        // SAFETY: A null zone selects the default one, `locale` is a C string,
        // and the pattern is only read for the given length.
        let format = unsafe {
            sys::udat_open(
                time,
                date,
                locale.as_ptr(),
                ptr::null(),
                -1,
                pattern.as_ptr(),
                i32::try_from(pattern.len()).ok()?,
                &mut status,
            )
        };
        let format = Self(NonNull::new(format)?);
        check(status)?;
        Some(format)
    }

    pub fn format(&self, calendar: &Calendar) -> Option<String> {
        let millis = calendar.millis()?;
        let mut status = 0;
        let mut buffer = [0; BUFFER_LENGTH];
        // SAFETY: The handle is open and the buffer has the given length. The
        // field position is optional.
        let length = unsafe {
            sys::udat_format(
                self.0.as_ptr(),
                millis,
                buffer.as_mut_ptr(),
                BUFFER_LENGTH as i32,
                ptr::null_mut(),
                &mut status,
            )
        };
        to_string(&buffer, length, status)
    }
}

impl Drop for DateFormat {
    fn drop(&mut self) {
        // SAFETY: The handle is open and not used afterwards.
        unsafe { sys::udat_close(self.0.as_ptr()) };
    }
}
