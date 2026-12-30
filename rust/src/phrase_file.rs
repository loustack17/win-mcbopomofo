//! Edits of the files that hold one phrase and its reading per line. The files
//! belong to the user, so every other byte stays as it is.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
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
    let replaced = write_through(Path::new(&temporary_path), &kept)
        .and_then(|()| fs::rename(&temporary_path, path));
    if replaced.is_err() {
        let _ = fs::remove_file(&temporary_path);
    }
    replaced.map(|()| true)
}

/// Reaches the disk before returning, so that a power cut after the rename
/// cannot leave an empty file.
fn write_through(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(content)?;
    file.sync_all()
}

/// Trailing blanks and the line end do not count, and comments never match.
fn is_line(line: &[u8], text: &str) -> bool {
    let last = line.iter().rposition(|byte| !b" \t\r\n".contains(byte));
    let trimmed = &line[..last.map_or(0, |last| last + 1)];
    !line.starts_with(b"#") && trimmed == text.as_bytes()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::test_support::TemporaryDirectory;

    const WANTED: &str = "詞 ㄘˊ";

    fn file_holding(directory: &TemporaryDirectory, content: &[u8]) -> PathBuf {
        let path = directory.path().join("phrases.txt");
        fs::write(&path, content).unwrap();
        path
    }

    fn names_in(directory: &TemporaryDirectory) -> Vec<String> {
        let entries = fs::read_dir(directory.path()).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name());
        let mut names: Vec<String> = names.map(|name| name.into_string().unwrap()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_line_is_appended_on_a_line_of_its_own() {
        let cases: [(&[u8], &[&str]); 9] = [
            (b"", &[WANTED, "\n"]),
            (b"a b\n", &[WANTED, "\n"]),
            (b"a b\r\n", &[WANTED, "\n"]),
            (b"a b", &["\n", WANTED, "\n"]),
            (b"a b\r", &["\n", WANTED, "\n"]),
            (b"# \xff\n\n", &[WANTED, "\n"]),
            ("# 詞 ㄘˊ\n".as_bytes(), &[WANTED, "\n"]),
            ("好詞 ㄘˊ\n詞 ㄘˊ-ㄘˊ\n".as_bytes(), &[WANTED, "\n"]),
            (" 詞 ㄘˊ\n詞  ㄘˊ\n".as_bytes(), &[WANTED, "\n"]),
        ];
        for (before, addition) in cases {
            let directory = TemporaryDirectory::new();
            let path = file_holding(&directory, before);
            assert!(add_line(&path, WANTED).unwrap(), "{before:?}");
            let addition = addition.concat().replace('\n', LINE_END);
            let expected = [before, addition.as_bytes()].concat();
            assert_eq!(fs::read(&path).unwrap(), expected, "{before:?}");
        }
    }

    #[test]
    fn a_line_that_is_there_is_not_appended_again() {
        for before in [
            "詞 ㄘˊ",
            "詞 ㄘˊ\n",
            "詞 ㄘˊ\r\n",
            "詞 ㄘˊ \t \n",
            "詞 ㄘˊ\t\r\na b\n",
            "a b\r\n詞 ㄘˊ",
        ] {
            let directory = TemporaryDirectory::new();
            let path = file_holding(&directory, before.as_bytes());
            assert!(!add_line(&path, WANTED).unwrap(), "{before:?}");
            assert_eq!(fs::read(&path).unwrap(), before.as_bytes(), "{before:?}");
        }
    }

    #[test]
    fn only_the_matching_lines_are_removed() {
        let cases: [(&[u8], &[u8]); 7] = [
            ("詞 ㄘˊ\n".as_bytes(), b""),
            ("詞 ㄘˊ".as_bytes(), b""),
            ("a b\n詞 ㄘˊ".as_bytes(), b"a b\n"),
            (
                "詞 ㄘˊ\r\na b\r\n詞 ㄘˊ \t\nc d\n詞 ㄘˊ".as_bytes(),
                b"a b\r\nc d\n",
            ),
            (
                b"\xff\xfe \x80\r\n\n\r\n\xe8\xa9\x9e \xe3\x84\x98\xcb\x8a\nlast \x00",
                b"\xff\xfe \x80\r\n\n\r\nlast \x00",
            ),
            (
                "# 詞 ㄘˊ\n詞 ㄘˊ\n好詞 ㄘˊ\n 詞 ㄘˊ\n詞 ㄘˊ-ㄘˊ\n".as_bytes(),
                "# 詞 ㄘˊ\n好詞 ㄘˊ\n 詞 ㄘˊ\n詞 ㄘˊ-ㄘˊ\n".as_bytes(),
            ),
            ("\n詞 ㄘˊ\n\n".as_bytes(), b"\n\n"),
        ];
        for (before, after) in cases {
            let directory = TemporaryDirectory::new();
            let path = file_holding(&directory, before);
            assert!(remove_line(&path, WANTED).unwrap(), "{before:?}");
            assert_eq!(fs::read(&path).unwrap(), after, "{before:?}");
            assert_eq!(names_in(&directory), ["phrases.txt"]);
        }
    }

    #[test]
    fn a_comment_is_never_the_wanted_line() {
        let directory = TemporaryDirectory::new();
        let path = file_holding(&directory, b"#a b\n");

        assert!(!remove_line(&path, "#a b").unwrap());
        assert!(add_line(&path, "#a b").unwrap());
        let expected = format!("#a b\n#a b{LINE_END}");
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    }

    #[test]
    fn a_file_without_the_line_is_not_written() {
        let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        for before in [
            &b""[..],
            b"a b",
            b"a b\r\n\xff\n\n",
            "# 詞 ㄘˊ\n".as_bytes(),
        ] {
            let directory = TemporaryDirectory::new();
            let path = file_holding(&directory, before);
            let file = OpenOptions::new().write(true).open(&path).unwrap();
            file.set_modified(long_ago).unwrap();
            drop(file);

            assert!(!remove_line(&path, WANTED).unwrap(), "{before:?}");
            assert_eq!(fs::read(&path).unwrap(), before);
            assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), long_ago);
            assert_eq!(names_in(&directory), ["phrases.txt"]);
        }
    }

    #[test]
    fn a_missing_file_is_not_created() {
        let directory = TemporaryDirectory::new();
        let path = directory.path().join("phrases.txt");
        for result in [add_line(&path, WANTED), remove_line(&path, WANTED)] {
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
        }
        assert_eq!(names_in(&directory), [""; 0]);
    }

    #[test]
    fn the_file_is_kept_when_its_new_content_cannot_be_written() {
        let directory = TemporaryDirectory::new();
        let content = "詞 ㄘˊ\na b\n".as_bytes();
        let path = file_holding(&directory, content);
        // Nothing can be written where a directory is.
        fs::create_dir(directory.path().join("phrases.txt.tmp")).unwrap();

        assert!(remove_line(&path, WANTED).is_err());
        assert_eq!(fs::read(&path).unwrap(), content);
    }
}
