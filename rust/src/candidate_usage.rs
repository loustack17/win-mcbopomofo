//! Counts how often the user explicitly picks each candidate.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::PathBuf;

/// Below this, an occasional choice would already move candidates around.
const MINIMUM_SELECTIONS: usize = 2;

/// Counts by reading and value. The file holds one
/// `count<TAB>reading<TAB>value` record per line.
#[derive(Debug, Default)]
struct SelectionCounts(BTreeMap<String, BTreeMap<String, usize>>);

struct Record<'a> {
    reading: &'a str,
    value: &'a str,
    count: usize,
}

impl SelectionCounts {
    fn parse(file_content: &[u8]) -> Self {
        let mut counts = Self::default();
        let lines = file_content.split(|&b| b == b'\n');
        for record in lines.filter_map(parse_record) {
            counts.set_count(record.reading, record.value, record.count);
        }
        counts
    }

    fn count_of(&self, reading: &str, value: &str) -> usize {
        self.0
            .get(reading)
            .and_then(|values| values.get(value))
            .copied()
            .unwrap_or(0)
    }

    fn set_count(&mut self, reading: &str, value: &str, count: usize) {
        self.0
            .entry(reading.to_owned())
            .or_default()
            .insert(value.to_owned(), count);
    }
}

impl fmt::Display for SelectionCounts {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (reading, values) in &self.0 {
            for (value, count) in values {
                writeln!(formatter, "{count}\t{reading}\t{value}")?;
            }
        }
        Ok(())
    }
}

/// Without a path the counts are only kept in memory.
#[derive(Debug, Default)]
pub struct CandidateUsage {
    path: Option<PathBuf>,
    file_was_present: bool,
    counts: SelectionCounts,
}

impl CandidateUsage {
    pub fn open(path: PathBuf) -> Self {
        let file_content = fs::read(&path).ok();
        let counts = file_content.as_deref().map(SelectionCounts::parse);
        Self {
            file_was_present: file_content.is_some(),
            counts: counts.unwrap_or_default(),
            path: Some(path),
        }
    }

    /// The count is kept in memory even if saving fails.
    pub fn record(&mut self, reading: &str, value: &str) -> io::Result<()> {
        if !fits_in_record(reading) || !fits_in_record(value) {
            return Ok(());
        }
        self.clear_if_file_was_deleted();

        let count = self.counts.count_of(reading, value).saturating_add(1);
        self.counts.set_count(reading, value, count);

        let saved = self.save();
        self.file_was_present = self.path.is_some() && saved.is_ok();
        saved
    }

    pub fn weight(&self, reading: &str, value: &str) -> usize {
        match self.counts.count_of(reading, value) {
            count if count < MINIMUM_SELECTIONS => 0,
            count => count,
        }
    }

    /// Deleting the file is how the user resets the counts while running.
    fn clear_if_file_was_deleted(&mut self) {
        if self.file_was_present
            && let Some(path) = &self.path
            && matches!(path.try_exists(), Ok(false))
        {
            self.counts.0.clear();
        }
    }

    /// Writes a temporary file first, so that an interrupted write does not
    /// lose the existing counts.
    fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut temporary_path = path.clone().into_os_string();
        temporary_path.push(".tmp");
        fs::write(&temporary_path, self.counts.to_string())?;
        fs::rename(&temporary_path, path)
    }
}

fn fits_in_record(field: &str) -> bool {
    !field.is_empty() && !field.contains(['\t', '\r', '\n'])
}

fn parse_record(line: &[u8]) -> Option<Record<'_>> {
    let line = std::str::from_utf8(line).ok()?;
    let mut fields = line.strip_suffix('\r').unwrap_or(line).splitn(3, '\t');
    let count = fields.next()?.parse().ok().filter(|&count| count > 0)?;
    let reading = fields.next().filter(|field| fits_in_record(field))?;
    let value = fields.next().filter(|field| fits_in_record(field))?;
    Some(Record {
        reading,
        value,
        count,
    })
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
        assert_eq!(usage.counts.to_string(), "2\tㄕˋ\t市\n");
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
        assert_eq!(usage.counts.to_string(), "");
    }
}
