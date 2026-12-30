//! What the files of the user directory have in common.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, SystemTime};

/// Waited one after the other for another program to let go of a file, short
/// enough not to be noticed while typing.
const PAUSES: [Duration; 4] = [
    Duration::from_millis(10),
    Duration::from_millis(20),
    Duration::from_millis(30),
    Duration::from_millis(40),
];

/// None if there is no file.
pub fn modification_time(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|file| file.modified()).ok()
}

/// Gives the file its new content, or leaves it as it was.
pub fn replace(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut temporary_path = OsString::from(path);
    temporary_path.push(".tmp");
    let replaced = write_through(Path::new(&temporary_path), content)
        .and_then(|()| retry_while_held(|| fs::rename(&temporary_path, path), thread::sleep));
    if replaced.is_err() {
        let _ = fs::remove_file(&temporary_path);
    }
    replaced
}

/// Reaches the disk before returning, so that a power cut after the rename
/// cannot leave an empty file.
fn write_through(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(content)?;
    file.sync_all()
}

fn retry_while_held(
    mut operation: impl FnMut() -> io::Result<()>,
    mut wait: impl FnMut(Duration),
) -> io::Result<()> {
    for pause in PAUSES {
        match operation() {
            Err(error) if is_held(&error) => wait(pause),
            result => return result,
        }
    }
    operation()
}

/// Whether another program has the file open in a way that forbids the change.
fn is_held(error: &io::Error) -> bool {
    const ERROR_SHARING_VIOLATION: i32 = 32;
    error.kind() == io::ErrorKind::PermissionDenied
        || (cfg!(windows) && error.raw_os_error() == Some(ERROR_SHARING_VIOLATION))
}
