//! Phrase files sorted by key, mapped and searched in place so that only the
//! parts that are read get paged in.

use std::borrow::Cow;
use std::fs::{self, File};
use std::io::{self, BufRead};
use std::ops::Deref;
use std::path::Path;

use memmap2::Mmap;

const HEADER: &[u8] = b"# format org.openvanilla.mcbopomofo.sorted";

#[derive(Clone, Copy, Debug)]
pub enum TextSource<'a> {
    File(&'a Path),
    Memory(&'a [u8]),
}

impl<'a> TextSource<'a> {
    /// Copies a file instead of mapping it, so that the user can still edit it.
    pub fn read(self) -> io::Result<Cow<'a, [u8]>> {
        match self {
            Self::File(path) => fs::read(path).map(Cow::Owned),
            Self::Memory(text) => Ok(Cow::Borrowed(text)),
        }
    }
}

#[derive(Debug)]
enum TableBytes {
    Mapped(Mmap),
    Owned(Vec<u8>),
}

impl TableBytes {
    fn load(source: TextSource) -> io::Result<Self> {
        match source {
            TextSource::File(path) => Self::map(path),
            TextSource::Memory(text) => {
                // A C string literal brings its NUL along.
                let text = text.strip_suffix(b"\0").unwrap_or(text);
                Ok(Self::Owned(text.to_vec()))
            }
        }
    }

    fn map(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        // An empty file cannot be mapped on Windows.
        if file.metadata()?.len() == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        // SAFETY: Only installed dictionaries are mapped. They are not modified
        // while the input method runs; upgrades replace the files.
        unsafe { Mmap::map(&file) }.map(Self::Mapped)
    }
}

impl Deref for TableBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Self::Mapped(map) => map,
            Self::Owned(text) => text,
        }
    }
}

#[derive(Debug)]
pub struct PhraseTable {
    bytes: TableBytes,
    rows_start: usize,
    has_header: bool,
}

impl PhraseTable {
    /// A file without the header has no rows. Text in memory may omit it.
    pub fn open(source: TextSource) -> io::Result<Self> {
        let bytes = TableBytes::load(source)?;
        let has_header = bytes.starts_with(HEADER);
        let rows_start = match source {
            _ if has_header => end_of_header(&bytes),
            TextSource::File(_) => bytes.len(),
            TextSource::Memory(_) => 0,
        };
        Ok(Self {
            bytes,
            rows_start,
            has_header,
        })
    }

    pub fn has_header(&self) -> bool {
        self.has_header
    }

    pub fn rows_with_prefix<P: AsRef<[u8]>>(&self, prefix: P) -> impl Iterator<Item = &[u8]> {
        let rows = &self.bytes[self.rows_start..];
        rows[lower_bound(rows, prefix.as_ref())..]
            .split_inclusive(|&b| b == b'\n')
            .map(without_line_break)
            .take_while(move |row| row.starts_with(prefix.as_ref()))
    }
}

/// What follows the first column of a row.
pub fn after_key(row: &[u8]) -> Option<&[u8]> {
    row.splitn(2, |&b| b == b' ').nth(1)
}

/// The number that a column starts with.
pub fn parse_score(column: &[u8]) -> Option<f64> {
    let text = std::str::from_utf8(column).ok()?;
    text.split_ascii_whitespace().next()?.parse().ok()
}

fn end_of_header(bytes: &[u8]) -> usize {
    let line_breaks = bytes[HEADER.len()..]
        .iter()
        .take_while(|&&b| b == b'\r' || b == b'\n');
    HEADER.len() + line_breaks.count()
}

fn without_line_break(line: &[u8]) -> &[u8] {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    line.strip_suffix(b"\r").unwrap_or(line)
}

/// Returns the start of the first line that does not sort before `prefix`.
///
/// Every byte of `prefix` must sort after the line break bytes, as printable
/// text does. A line shorter than the prefix then compares as smaller without
/// having to find where it ends.
fn lower_bound(sorted_lines: &[u8], prefix: &[u8]) -> usize {
    debug_assert!(prefix.iter().all(|&b| b > b'\r'));
    // Both bounds are always the start of a line or the end.
    let (mut low, mut high) = (0, sorted_lines.len());
    while low < high {
        let probe = low + (high - low) / 2;
        let line_start = low + last_line_start(&sorted_lines[low..probe]);
        let line_end_limit = sorted_lines.len().min(line_start + prefix.len());
        if &sorted_lines[line_start..line_end_limit] < prefix {
            low = probe + first_line_length(&sorted_lines[probe..]);
        } else {
            high = line_start;
        }
    }
    low
}

fn last_line_start(text: &[u8]) -> usize {
    let last_break = text.iter().rposition(|&b| b == b'\n');
    last_break.map_or(0, |position| position + 1)
}

fn first_line_length(mut text: &[u8]) -> usize {
    // `skip_until` uses the standard library's fast byte search.
    text.skip_until(b'\n').expect("reading a slice cannot fail")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TemporaryDirectory;

    fn table(text: &str) -> PhraseTable {
        PhraseTable::open(TextSource::Memory(text.as_bytes())).unwrap()
    }

    fn rows<'a>(table: &'a PhraseTable, prefix: &str) -> Vec<&'a str> {
        table
            .rows_with_prefix(prefix)
            .map(|row| std::str::from_utf8(row).unwrap())
            .collect()
    }

    #[test]
    fn finds_the_rows_with_a_prefix() {
        let table = table("a 1\na 2\na 3\nb 42\nb 1\nb 2\nc 7\nd 1");
        for (prefix, expected) in [
            ("a", &["a 1", "a 2", "a 3"][..]),
            ("a ", &["a 1", "a 2", "a 3"]),
            ("a 1", &["a 1"]),
            ("b", &["b 42", "b 1", "b 2"]),
            ("c", &["c 7"]),
            ("d", &["d 1"]),
            ("d 1", &["d 1"]),
            ("d 2", &[]),
            ("e", &[]),
            ("A", &[]),
        ] {
            assert_eq!(rows(&table, prefix), expected, "{prefix}");
        }
    }

    #[test]
    fn finds_every_key_of_a_sorted_text() {
        let keys: Vec<String> = (1..200)
            .map(|i| "k".repeat(i % 7 + 1) + &"z".repeat(i))
            .collect();
        let mut sorted: Vec<String> = keys.iter().map(|key| format!("{key} v")).collect();
        sorted.sort();
        for line_break in ["\n", "\r\n"] {
            let table = table(&sorted.join(line_break));
            for key in &keys {
                assert_eq!(rows(&table, &format!("{key} ")), [format!("{key} v")]);
                assert_eq!(rows(&table, &format!("{key}a ")), [] as [&str; 0]);
            }
        }
    }

    #[test]
    fn a_line_shorter_than_the_prefix_sorts_before_it() {
        for line_break in ["\n", "\r\n"] {
            let table = table(&["a", "ab", "abc"].join(line_break));
            assert_eq!(rows(&table, "ab"), ["ab", "abc"]);
            assert_eq!(rows(&table, "abc"), ["abc"]);
            assert_eq!(rows(&table, "abcd"), [] as [&str; 0]);
        }
    }

    #[test]
    fn a_header_is_skipped() {
        for text in [
            "# format org.openvanilla.mcbopomofo.sorted\na",
            "# format org.openvanilla.mcbopomofo.sorted\r\n\r\na\0",
        ] {
            let table = table(text);
            assert!(table.has_header());
            assert_eq!(rows(&table, ""), ["a"]);
        }
        for text in ["a", "## format org.openvanilla.mcbopomofo.sorted\na", ""] {
            assert!(!table(text).has_header(), "{text}");
        }
    }

    #[test]
    fn files_need_the_header_and_some_content() {
        let directory = TemporaryDirectory::new();
        let path = directory.path().join("table.txt");
        fs::write(&path, "a 1\n").unwrap();
        let without_header = PhraseTable::open(TextSource::File(&path)).unwrap();
        assert_eq!(without_header.rows_with_prefix("a").count(), 0);
        // Windows does not let a mapped file be overwritten.
        drop(without_header);
        fs::write(&path, "").unwrap();
        assert!(PhraseTable::open(TextSource::File(&path)).is_err());
        fs::remove_file(&path).unwrap();
        assert!(PhraseTable::open(TextSource::File(&path)).is_err());
    }
}
