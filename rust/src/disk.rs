//! What the files of the user directory have in common.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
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
    let temporary_path = unique_temporary_path(path);
    let replaced = write_through(&temporary_path, content)
        .and_then(|()| retry_while_held(|| fs::rename(&temporary_path, path), thread::sleep));
    if replaced.is_err() {
        let _ = fs::remove_file(&temporary_path);
    }
    replaced
}

/// The settings program and the server may save the same file at the same time.
fn unique_temporary_path(path: &Path) -> PathBuf {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let process = std::process::id();
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let mut unique = OsString::from(path);
    unique.push(format!(".{process}-{count}.tmp"));
    unique.into()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TemporaryDirectory;

    /// What a rename that fails `denials` times with `kind` comes to, with the
    /// number of attempts and the pauses taken.
    fn renaming(denials: usize, kind: io::ErrorKind) -> (bool, usize, Vec<Duration>) {
        let mut attempts = 0;
        let mut pauses = Vec::new();
        let result = retry_while_held(
            || {
                attempts += 1;
                if attempts > denials {
                    Ok(())
                } else {
                    Err(kind.into())
                }
            },
            |pause| pauses.push(pause),
        );
        (result.is_ok(), attempts, pauses)
    }

    #[test]
    fn a_held_file_is_tried_again_after_each_pause() {
        for denials in 0..=PAUSES.len() {
            let outcome = renaming(denials, io::ErrorKind::PermissionDenied);
            let expected = (true, denials + 1, PAUSES[..denials].to_vec());
            assert_eq!(outcome, expected);
        }
    }

    #[test]
    fn a_file_that_stays_held_is_given_up() {
        let outcome = renaming(usize::MAX, io::ErrorKind::PermissionDenied);
        assert_eq!(outcome, (false, PAUSES.len() + 1, PAUSES.to_vec()));
    }

    #[test]
    fn another_failure_is_not_tried_again() {
        let outcome = renaming(usize::MAX, io::ErrorKind::NotFound);
        assert_eq!(outcome, (false, 1, Vec::new()));
    }

    fn entries_of(directory: &TemporaryDirectory) -> usize {
        fs::read_dir(directory.path()).unwrap().count()
    }

    #[test]
    fn every_replacement_has_a_temporary_file_of_its_own() {
        let path = Path::new("directory/file.ini");
        let first = unique_temporary_path(path);
        assert_ne!(first, unique_temporary_path(path));
        assert_eq!(first.parent(), path.parent());
        let process = std::process::id().to_string();
        assert!(first.to_string_lossy().contains(&process));
    }

    #[test]
    fn replacing_leaves_no_temporary_file() {
        let directory = TemporaryDirectory::new();
        let path = directory.write("file.ini", "old");
        replace(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert_eq!(entries_of(&directory), 1);
    }

    #[test]
    fn a_failed_replacement_leaves_no_temporary_file() {
        let directory = TemporaryDirectory::new();
        let path = directory.path().join("file.ini");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("kept"), "").unwrap();
        assert!(replace(&path, b"new").is_err());
        assert!(path.join("kept").exists());
        assert_eq!(entries_of(&directory), 1);
    }
}
