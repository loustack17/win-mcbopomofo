//! Counts how often the user explicitly picks each candidate.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;

/// Fewer selections than this do not affect the order, so that an occasional
/// choice does not move candidates around.
pub const MINIMUM_COUNT: usize = 2;

/// Selection counts, kept in memory and saved to a UTF-8 file with one
/// `count<TAB>reading<TAB>value` record per line when a path is given.
#[derive(Debug, Default)]
pub struct CandidateUsage {
    path: Option<PathBuf>,
    file_expected: bool,
    counts: BTreeMap<String, BTreeMap<String, usize>>,
}

impl CandidateUsage {
    /// Loads the existing counts. A missing or unreadable file counts as empty.
    pub fn open(path: PathBuf) -> Self {
        let mut usage = Self::default();
        if let Ok(data) = fs::read(&path) {
            usage.file_expected = true;
            for (reading, value, count) in data.split(|&b| b == b'\n').filter_map(parse_line) {
                usage.set(reading, value, count);
            }
        }
        usage.path = Some(path);
        usage
    }

    /// Adds one selection and saves. Deleting the file while running clears the
    /// counts at the next call. The count is kept in memory if saving fails.
    pub fn record(&mut self, reading: &str, value: &str) -> io::Result<()> {
        if !is_storable(reading) || !is_storable(value) {
            return Ok(());
        }
        if self.file_expected
            && let Some(path) = &self.path
            && matches!(path.try_exists(), Ok(false))
        {
            self.counts.clear();
        }

        let count = self.count(reading, value).saturating_add(1);
        self.set(reading, value, count);

        let result = self.save();
        self.file_expected = self.path.is_some() && result.is_ok();
        result
    }

    /// Returns 0 below `MINIMUM_COUNT` selections.
    pub fn weight(&self, reading: &str, value: &str) -> usize {
        match self.count(reading, value) {
            count if count < MINIMUM_COUNT => 0,
            count => count,
        }
    }

    fn count(&self, reading: &str, value: &str) -> usize {
        self.counts
            .get(reading)
            .and_then(|values| values.get(value))
            .copied()
            .unwrap_or(0)
    }

    fn set(&mut self, reading: &str, value: &str, count: usize) {
        self.counts
            .entry(reading.to_owned())
            .or_default()
            .insert(value.to_owned(), count);
    }

    /// Writes a temporary file first, so that an interrupted write does not
    /// lose the existing counts.
    fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut data = String::new();
        for (reading, values) in &self.counts {
            for (value, count) in values {
                data.push_str(&format!("{count}\t{reading}\t{value}\n"));
            }
        }
        let mut temporary = path.clone().into_os_string();
        temporary.push(".tmp");
        fs::write(&temporary, data)?;
        fs::rename(&temporary, path)
    }
}

fn is_storable(field: &str) -> bool {
    !field.is_empty() && !field.contains(['\t', '\r', '\n'])
}

fn parse_line(line: &[u8]) -> Option<(&str, &str, usize)> {
    let line = std::str::from_utf8(line).ok()?;
    let mut fields = line.strip_suffix('\r').unwrap_or(line).splitn(3, '\t');
    let count = fields.next()?.parse().ok().filter(|&count| count > 0)?;
    let reading = fields.next().filter(|field| is_storable(field))?;
    let value = fields.next().filter(|field| is_storable(field))?;
    Some((reading, value, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("mcbopomofo-測試-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn file(&self) -> PathBuf {
            self.0.join("candidate-usage.txt")
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn counts_start_affecting_order_at_the_minimum() {
        let mut usage = CandidateUsage::default();
        usage.record("ㄕˋ", "示").unwrap();
        assert_eq!(usage.weight("ㄕˋ", "示"), 0);
        usage.record("ㄕˋ", "示").unwrap();
        assert_eq!(usage.weight("ㄕˋ", "示"), 2);
        assert_eq!(usage.weight("ㄕˋ", "是"), 0);
    }

    #[test]
    fn file_format_is_stable_and_reloads() {
        let directory = TestDirectory::new("format");
        let mut usage = CandidateUsage::open(directory.file());
        for value in ["示", "是", "示"] {
            usage.record("ㄕˋ", value).unwrap();
        }
        assert_eq!(
            fs::read_to_string(directory.file()).unwrap(),
            "1\tㄕˋ\t是\n2\tㄕˋ\t示\n"
        );
        assert_eq!(
            CandidateUsage::open(directory.file()).weight("ㄕˋ", "示"),
            2
        );
    }

    #[test]
    fn malformed_lines_are_skipped() {
        let directory = TestDirectory::new("malformed");
        let mut data = "garbage\n\n-\tㄕˋ\t是\n0\tㄕˋ\t事\n3\tㄕˋ\n9\t\t事\n"
            .as_bytes()
            .to_vec();
        data.extend_from_slice(b"5\t\xff\xfe\tx\n");
        data.extend_from_slice("2\tㄕˋ\t市\r\n".as_bytes());
        fs::write(directory.file(), data).unwrap();
        let usage = CandidateUsage::open(directory.file());
        assert_eq!(usage.weight("ㄕˋ", "市"), 2);
        assert_eq!(usage.counts.len(), 1);
        assert_eq!(usage.counts["ㄕˋ"].len(), 1);
    }

    #[test]
    fn deleting_the_file_clears_counts() {
        let directory = TestDirectory::new("deleted");
        let mut usage = CandidateUsage::open(directory.file());
        for _ in 0..3 {
            usage.record("ㄕˋ", "市").unwrap();
        }
        fs::remove_file(directory.file()).unwrap();
        usage.record("ㄕˋ", "事").unwrap();
        assert_eq!(usage.weight("ㄕˋ", "市"), 0);
    }

    #[test]
    fn save_failure_is_reported_and_keeps_counting() {
        let directory = TestDirectory::new("unwritable");
        let mut usage = CandidateUsage::open(directory.0.join("missing").join("usage.txt"));
        assert!(usage.record("ㄕˋ", "市").is_err());
        assert!(usage.record("ㄕˋ", "市").is_err());
        assert_eq!(usage.weight("ㄕˋ", "市"), 2);
    }

    #[test]
    fn fields_that_would_break_the_format_are_ignored() {
        let mut usage = CandidateUsage::default();
        for value in ["", "a\tb", "a\nb"] {
            usage.record("ㄕˋ", value).unwrap();
        }
        assert!(usage.counts.is_empty());
    }
}
