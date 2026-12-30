//! Edits of the files that hold one phrase and its reading per line. The files
//! belong to the user, so every other byte stays as it is.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use crate::LINE_END;

/// Appends the line unless the file already holds it.
pub fn add_line(path: &Path, wanted: &str) -> io::Result<bool> {
    let content = fs::read(path)?;
    let mut lines = content.split(|&byte| byte == b'\n');
    if lines.any(|line| is_line(line, wanted)) {
        return Ok(false);
    }
    let is_unfinished = content.last().is_some_and(|&byte| byte != b'\n');
    let separator = if is_unfinished { LINE_END } else { "" };
    let addition = format!("{separator}{wanted}{LINE_END}");
    let mut file = OpenOptions::new().append(true).open(path)?;
    file.write_all(addition.as_bytes())?;
    Ok(true)
}

/// Removes every such line. The file is replaced only once its new content is
/// written.
pub fn remove_line(path: &Path, unwanted: &str) -> io::Result<bool> {
    let content = fs::read(path)?;
    let lines = content.split_inclusive(|&byte| byte == b'\n');
    let kept: Vec<u8> = lines
        .filter(|line| !is_line(line, unwanted))
        .flatten()
        .copied()
        .collect();
    if kept.len() == content.len() {
        return Ok(false);
    }
    let mut temporary_path = OsString::from(path);
    temporary_path.push(".tmp");
    let replaced =
        fs::write(&temporary_path, kept).and_then(|()| fs::rename(&temporary_path, path));
    if replaced.is_err() {
        let _ = fs::remove_file(&temporary_path);
    }
    replaced.map(|()| true)
}

/// Trailing blanks and the line end do not count, and comments never match.
fn is_line(line: &[u8], text: &str) -> bool {
    let last = line.iter().rposition(|byte| !b" \t\r\n".contains(byte));
    let trimmed = &line[..last.map_or(0, |last| last + 1)];
    !line.starts_with(b"#") && trimmed == text.as_bytes()
}
