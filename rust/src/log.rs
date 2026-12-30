//! The server log in the temporary directory, off until enabled.

use std::ffi::OsString;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::LINE_END;

const FILE_NAME: &str = "mcbopomofo_server.log";
const MAXIMUM_BYTES: u64 = 10 * 1024 * 1024;
const ROTATED_FILES: u32 = 3;

static ENABLED: AtomicBool = AtomicBool::new(false);
static WRITING: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum Level {
    Error,
    Info,
    Warn,
    Debug,
}

impl Level {
    fn name(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Debug => "DEBUG",
        }
    }
}

pub fn path() -> PathBuf {
    std::env::temp_dir().join(FILE_NAME)
}

pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn info(message: fmt::Arguments) {
    if is_enabled() {
        write(Level::Info, message.to_string().as_bytes());
    }
}

pub fn warn(message: fmt::Arguments) {
    if is_enabled() {
        write(Level::Warn, message.to_string().as_bytes());
    }
}

/// The message is written as it is, which need not be UTF-8.
pub fn write(level: Level, message: &[u8]) {
    static FIRST_MESSAGE: LazyLock<Instant> = LazyLock::new(Instant::now);
    if !is_enabled() {
        return;
    }
    let line = line(std::process::id(), FIRST_MESSAGE.elapsed(), level, message);
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    // A log that cannot be written must not disturb typing.
    let _ = append(&path(), &line, MAXIMUM_BYTES);
}

fn line(process: u32, elapsed: Duration, level: Level, message: &[u8]) -> Vec<u8> {
    let elapsed = elapsed.as_millis();
    let prefix = format!("[{process}][+{elapsed}ms] [{}] ", level.name());
    [prefix.as_bytes(), message, LINE_END.as_bytes()].concat()
}

fn append(path: &Path, line: &[u8], maximum_bytes: u64) -> io::Result<()> {
    let is_full = |file: fs::Metadata| file.is_file() && file.len() >= maximum_bytes;
    if fs::metadata(path).is_ok_and(is_full) {
        rotate(path);
    }
    let mut file = OpenOptions::new().append(true).create(true).open(path)?;
    file.write_all(line)
}

fn rotate(path: &Path) {
    let rotated = |number: u32| {
        let mut name = OsString::from(path);
        name.push(format!(".{number}"));
        PathBuf::from(name)
    };
    // A file that cannot be moved is appended to instead.
    let _ = fs::remove_file(rotated(ROTATED_FILES));
    for number in (1..ROTATED_FILES).rev() {
        let _ = fs::rename(rotated(number), rotated(number + 1));
    }
    let _ = fs::rename(path, rotated(1));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TemporaryDirectory;

    #[test]
    fn a_full_log_is_rotated_before_the_next_line() {
        let directory = TemporaryDirectory::new();
        let log = directory.path().join(FILE_NAME);
        for line in ["1", "2", "3", "4", "5"] {
            append(&log, line.as_bytes(), 1).unwrap();
        }
        let read = |name: &str| fs::read_to_string(directory.path().join(name)).unwrap();
        assert_eq!(read(FILE_NAME), "5");
        assert_eq!(read("mcbopomofo_server.log.1"), "4");
        assert_eq!(read("mcbopomofo_server.log.3"), "2");
        assert!(!directory.path().join("mcbopomofo_server.log.4").exists());
    }
}
