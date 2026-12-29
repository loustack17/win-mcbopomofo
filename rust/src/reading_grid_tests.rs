// Based on Gramambular 2, Copyright (c) 2022 and onwards Lukhnos Liu, MIT License (see LICENSE.txt).

use std::collections::HashMap;

use super::*;
use crate::test_language_model::{SAMPLE_DATA, SampleModel, unigram};

const MORE_WORDS: &str = "
ㄍㄠ 高 -2.9396
ㄖㄜˋ 熱 -3.6024
ㄍㄠㄖㄜˋ 高熱 -6.1526
ㄏㄨㄛˇ 火 -3.6966
ㄏㄨㄛˇ 🔥 -8
ㄧㄢˋ 焰 -5.4466
ㄏㄨㄛˇㄧㄢˋ 火焰 -5.6231
ㄏㄨㄛˇㄧㄢˋ 🔥 -8
ㄨㄟˊ 危 -3.9832
ㄒㄧㄢˇ 險 -3.7810
ㄨㄟˊㄒㄧㄢˇ 危險 -4.2623
";

/// Offers the reading itself for every reading.
fn echo(reading: &str) -> Vec<Unigram> {
    vec![unigram(reading, -1.0)]
}

/// Has words for single readings only and counts the lookups.
#[derive(Default)]
struct CountingModel(HashMap<String, usize>);

impl CountingModel {
    fn unigrams(&mut self, reading: &str) -> Vec<Unigram> {
        *self.0.entry(reading.to_owned()).or_default() += 1;
        if reading.contains(SEPARATOR) {
            Vec::new()
        } else {
            echo(reading)
        }
    }

    fn lookups(&self) -> usize {
        self.0.values().sum()
    }

    fn lookups_of(&self, reading: &str) -> usize {
        self.0.get(reading).copied().unwrap_or(0)
    }

    fn insert(&mut self, grid: &mut ReadingGrid, readings: &str) {
        for reading in readings.split_whitespace() {
            assert!(grid.insert_reading(reading, |r| self.unigrams(r)));
        }
    }
}

fn grid_of(readings: &str, unigrams_of: impl Fn(&str) -> Vec<Unigram>) -> ReadingGrid {
    let mut grid = ReadingGrid::default();
    insert_all(&mut grid, readings, unigrams_of);
    grid
}

fn insert_all(grid: &mut ReadingGrid, readings: &str, unigrams_of: impl Fn(&str) -> Vec<Unigram>) {
    for reading in readings.split_whitespace() {
        assert!(grid.insert_reading(reading, &unigrams_of));
    }
}

fn sample_grid(data: &str, readings: &str) -> ReadingGrid {
    let model = SampleModel::new(data);
    grid_of(readings, |reading| model.unigrams(reading))
}

fn reading_of(grid: &ReadingGrid, start: usize, length: usize) -> &str {
    &grid.spans[start].node(length).unwrap().reading
}

fn joined_reading_of(grid: &ReadingGrid, start: usize, length: usize) -> String {
    reading_of(grid, start, length).replace(SEPARATOR, "")
}

fn values(grid: &ReadingGrid) -> Vec<String> {
    let walk = grid.walk();
    walk.nodes().iter().map(|node| node.value.clone()).collect()
}

fn choose(grid: &mut ReadingGrid, position: usize, value: &str) -> bool {
    grid.override_candidate(position, "", value, OverrideKind::WithHighScore)
}

#[test]
fn span_keeps_nodes_by_length() {
    let node = || Node::new("ㄍㄠ".to_owned(), echo("高")).unwrap();
    let mut span = Span::default();
    assert_eq!(span.max_length(), 0);
    span.set_node(1, node());
    assert_eq!(span.max_length(), 1);
    span.set_node(3, node());
    assert_eq!(span.max_length(), 3);
    assert!(span.node(1).is_some());
    assert!(span.node(2).is_none());
    assert!(span.node(3).is_some());
    assert!(span.node(MAXIMUM_SPAN_LENGTH).is_none());

    span.remove_nodes_longer_than(1);
    assert_eq!(span.max_length(), 1);
    assert!(span.node(3).is_none());
    span.remove_nodes_longer_than(0);
    assert_eq!(span.max_length(), 0);
    assert!(span.node(1).is_none());
}

#[test]
fn unigrams_are_ranked_by_score() {
    let words = vec![
        unigram("middle", -5.0),
        unigram("highest", -2.0),
        unigram("lowest", -10.0),
    ];
    let node = Node::new("foo".to_owned(), words).unwrap();
    let ranked: Vec<(&str, f64)> = node
        .unigrams
        .iter()
        .map(|u| (u.value.as_str(), u.score))
        .collect();
    assert_eq!(
        ranked,
        [("highest", -2.0), ("middle", -5.0), ("lowest", -10.0)]
    );
}

#[test]
fn basic_operations() {
    let mut grid = ReadingGrid::default();
    assert_eq!(grid.cursor(), 0);
    assert_eq!(grid.readings().len(), 0);

    assert!(grid.insert_reading("a", echo));
    assert_eq!(grid.cursor(), 1);
    assert_eq!(grid.readings().len(), 1);
    assert_eq!(grid.spans.len(), 1);
    assert_eq!(grid.spans[0].max_length(), 1);
    assert_eq!(reading_of(&grid, 0, 1), "a");

    assert!(grid.delete_before_cursor(echo));
    assert_eq!(grid.cursor(), 0);
    assert_eq!(grid.readings().len(), 0);
    assert_eq!(grid.spans.len(), 0);
}

#[test]
fn insertion_queries_each_combination_once() {
    let mut model = CountingModel::default();
    let mut grid = ReadingGrid::default();
    model.insert(&mut grid, "a b c d e f");

    assert_eq!(model.lookups(), 21);
    assert_eq!(model.lookups_of("a-b"), 1);
    assert_eq!(model.lookups_of("a-b-c-d-e-f"), 1);
    assert_eq!(model.lookups_of("e-f"), 1);
}

#[test]
fn insertion_only_queries_spans_containing_the_edit() {
    let mut model = CountingModel::default();
    let mut grid = ReadingGrid::default();
    model.insert(&mut grid, "a b c");

    grid.set_cursor(1);
    model.insert(&mut grid, "x");

    assert_eq!(model.lookups(), 12);
    for reading in ["b-c", "a-x", "a-x-b-c", "x-b-c"] {
        assert_eq!(model.lookups_of(reading), 1);
    }
}

#[test]
fn insertion_at_the_beginning_preserves_lookup_results() {
    let mut model = CountingModel::default();
    let mut grid = ReadingGrid::default();
    model.insert(&mut grid, "b c");

    grid.set_cursor(0);
    model.insert(&mut grid, "a");

    assert_eq!(model.lookups(), 6);
    for reading in ["b-c", "a-b", "a-b-c"] {
        assert_eq!(model.lookups_of(reading), 1);
    }
}

#[test]
fn deletion_only_queries_spans_crossing_the_edit() {
    let mut model = CountingModel::default();
    let mut grid = ReadingGrid::default();
    model.insert(&mut grid, "a b c d");

    grid.set_cursor(2);
    assert!(grid.delete_before_cursor(|r| model.unigrams(r)));
    assert_eq!(model.lookups(), 12);
    for reading in ["a-c", "a-c-d", "c-d"] {
        assert_eq!(model.lookups_of(reading), 1);
    }

    grid.set_cursor(0);
    assert!(grid.delete_after_cursor(|r| model.unigrams(r)));
    assert_eq!(model.lookups(), 12);
    assert_eq!(grid.readings(), ["c", "d"]);
    assert_eq!(reading_of(&grid, 0, 1), "c");

    grid.set_cursor(2);
    assert!(grid.delete_before_cursor(|r| model.unigrams(r)));
    assert_eq!(model.lookups(), 12);
    assert_eq!(grid.readings(), ["c"]);
    assert_eq!(reading_of(&grid, 0, 1), "c");
}

#[test]
fn inserting_a_reading_the_grid_already_has() {
    let mut grid = grid_of("a", echo);
    let repeated = grid.readings()[0].clone();
    assert!(grid.insert_reading(&repeated, echo));
    assert_eq!(grid.readings(), ["a", "a"]);
    assert_eq!(reading_of(&grid, 1, 1), "a");
}

#[test]
fn invalid_operations() {
    let only_foo = |reading: &str| {
        if reading == "foo" {
            echo(reading)
        } else {
            Vec::new()
        }
    };
    let mut grid = ReadingGrid::default();
    assert!(!grid.insert_reading("bar", only_foo));
    assert!(!grid.insert_reading("", echo));
    assert!(!grid.insert_reading(SEPARATOR, echo));
    assert!(!grid.delete_before_cursor(only_foo));
    assert!(!grid.delete_after_cursor(only_foo));

    assert!(grid.insert_reading("foo", only_foo));
    assert!(grid.delete_before_cursor(only_foo));
    assert_eq!(grid.readings().len(), 0);
    assert!(grid.insert_reading("foo", only_foo));
    grid.set_cursor(0);
    assert!(grid.delete_after_cursor(only_foo));
    assert_eq!(grid.readings().len(), 0);
}

#[test]
fn delete_after_cursor() {
    let mut grid = grid_of("a", echo);
    grid.set_cursor(0);
    assert_eq!(grid.cursor(), 0);
    assert_eq!(grid.readings().len(), 1);
    assert_eq!(grid.spans.len(), 1);

    assert!(!grid.delete_before_cursor(echo));
    assert_eq!(grid.cursor(), 0);
    assert_eq!(grid.readings().len(), 1);

    assert!(grid.delete_after_cursor(echo));
    assert_eq!(grid.cursor(), 0);
    assert_eq!(grid.readings().len(), 0);
    assert_eq!(grid.spans.len(), 0);
}

fn assert_spans(grid: &ReadingGrid, expected: &[&[&str]]) {
    assert_eq!(grid.spans.len(), expected.len());
    for (start, readings) in expected.iter().enumerate() {
        assert_eq!(grid.spans[start].max_length(), readings.len());
        for (index, reading) in readings.iter().enumerate() {
            assert_eq!(reading_of(grid, start, index + 1), *reading);
        }
    }
}

#[test]
fn multiple_spans() {
    let grid = grid_of("a b c", echo);
    assert_eq!(grid.cursor(), 3);
    assert_eq!(grid.readings().len(), 3);
    assert_spans(&grid, &[&["a", "a-b", "a-b-c"], &["b", "b-c"], &["c"]]);
}

#[test]
fn span_deletion_at_the_end() {
    let mut grid = grid_of("a b c", echo);
    assert!(grid.delete_before_cursor(echo));
    assert_eq!(grid.cursor(), 2);
    assert_eq!(grid.readings().len(), 2);
    assert_spans(&grid, &[&["a", "a-b"], &["b"]]);
}

#[test]
fn span_deletion_from_the_middle() {
    let mut grid = grid_of("a b c", echo);
    grid.set_cursor(2);
    assert!(grid.delete_before_cursor(echo));
    assert_eq!(grid.cursor(), 1);
    assert_eq!(grid.readings().len(), 2);
    assert_spans(&grid, &[&["a", "a-c"], &["c"]]);
}

#[test]
fn span_deletion_from_the_middle_after_the_cursor() {
    let mut grid = grid_of("a b c", echo);
    grid.set_cursor(1);
    assert!(grid.delete_after_cursor(echo));
    assert_eq!(grid.cursor(), 1);
    assert_eq!(grid.readings().len(), 2);
    assert_spans(&grid, &[&["a", "a-c"], &["c"]]);
}

#[test]
fn span_insertion() {
    let mut grid = grid_of("a b c", echo);
    grid.set_cursor(1);
    assert!(grid.insert_reading("X", echo));
    assert_eq!(grid.cursor(), 2);
    assert_eq!(grid.readings().len(), 4);
    assert_spans(
        &grid,
        &[
            &["a", "a-X", "a-X-b", "a-X-b-c"],
            &["X", "X-b", "X-b-c"],
            &["b", "b-c"],
            &["c"],
        ],
    );
}

#[test]
fn long_grid_deletion() {
    let mut grid = grid_of("a b c d e f g h i j k l m n", echo);
    grid.set_cursor(7);
    assert!(grid.delete_before_cursor(echo));
    assert_eq!(grid.cursor(), 6);
    assert_eq!(grid.readings().len(), 13);
    assert_eq!(grid.spans.len(), 13);
    for (start, length, reading) in [
        (0, 6, "abcdef"),
        (1, 6, "bcdefh"),
        (1, 5, "bcdef"),
        (2, 6, "cdefhi"),
        (2, 5, "cdefh"),
        (3, 6, "defhij"),
        (4, 6, "efhijk"),
        (5, 6, "fhijkl"),
        (6, 6, "hijklm"),
        (7, 6, "ijklmn"),
        (8, 5, "jklmn"),
    ] {
        assert_eq!(joined_reading_of(&grid, start, length), reading);
    }
}

#[test]
fn long_grid_insertion() {
    let mut grid = grid_of("a b c d e f g h i j k l m n", echo);
    grid.set_cursor(7);
    assert!(grid.insert_reading("X", echo));
    assert_eq!(grid.cursor(), 8);
    assert_eq!(grid.readings().len(), 15);
    assert_eq!(grid.spans.len(), 15);
    for (start, length, reading) in [
        (0, 6, "abcdef"),
        (1, 6, "bcdefg"),
        (2, 6, "cdefgX"),
        (3, 6, "defgXh"),
        (3, 5, "defgX"),
        (4, 6, "efgXhi"),
        (4, 5, "efgXh"),
        (4, 4, "efgX"),
        (4, 3, "efg"),
        (5, 6, "fgXhij"),
        (6, 6, "gXhijk"),
        (7, 6, "Xhijkl"),
        (8, 6, "hijklm"),
    ] {
        assert_eq!(joined_reading_of(&grid, start, length), reading);
    }
}

#[test]
fn walks_a_very_long_grid() {
    let model = SampleModel::new("ㄧ 一 -2.08170692\nㄧㄧ 一一 -4.38468400\n");
    let grid = grid_of(&"ㄧ ".repeat(8001), |reading| model.unigrams(reading));
    assert_eq!(grid.walk().reading_count(), 8001);
}

#[test]
fn word_segmentation() {
    let model = SampleModel::reversed(SAMPLE_DATA);
    let grid = grid_of("高 科 技 公 司 的 年 終 獎 金", |reading| {
        model.unigrams(reading)
    });
    let walk = grid.walk();
    let readings: Vec<String> = walk
        .nodes()
        .iter()
        .map(|node| node.reading.replace(SEPARATOR, ""))
        .collect();
    assert_eq!(readings, ["高科技", "公司", "的", "年終", "獎金"]);
}

#[test]
fn input() {
    let model = SampleModel::new(SAMPLE_DATA);
    let unigrams_of = |reading: &str| model.unigrams(reading);
    let mut grid = grid_of("ㄍㄠ ㄐㄧˋ", unigrams_of);
    grid.set_cursor(1);
    assert!(grid.insert_reading("ㄎㄜ", unigrams_of));
    grid.set_cursor(0);
    assert!(grid.delete_after_cursor(unigrams_of));
    assert!(grid.insert_reading("ㄍㄠ", unigrams_of));
    grid.set_cursor(grid.readings().len());
    let rest = "ㄍㄨㄥ ㄙ ㄉㄜ˙ ㄋㄧㄢˊ ㄓㄨㄥ ㄐㄧㄤˇ ㄐㄧㄣ";
    insert_all(&mut grid, rest, unigrams_of);
    assert_eq!(values(&grid), ["高科技", "公司", "的", "年中", "獎金"]);

    assert_eq!(grid.readings().len(), 10);
    grid.set_cursor(7); // Before 年中
    let candidates = grid.candidates_at(grid.cursor());
    for value in ["年中", "年終", "中", "鍾"] {
        assert!(candidates.iter().any(|c| c.value == value));
    }

    assert!(choose(&mut grid, 7, "年終"));
    assert_eq!(values(&grid), ["高科技", "公司", "的", "年終", "獎金"]);
}

#[test]
fn override_resets_overlapping_nodes() {
    let mut grid = sample_grid(SAMPLE_DATA, "ㄍㄠ ㄎㄜ ㄐㄧˋ");
    grid.set_cursor(0);
    for (position, value, expected) in [
        (0, "膏", &["膏", "科技"][..]),
        (1, "高科技", &["高科技"]),
        (0, "膏", &["膏", "科技"]),
        (1, "柯", &["膏", "柯", "際"]),
        (2, "暨", &["膏", "柯", "暨"]),
        (3, "高科技", &["高科技"]),
    ] {
        assert!(choose(&mut grid, position, value));
        assert_eq!(values(&grid), expected);
    }
}

#[test]
fn override_resets_nodes_across_the_chosen_one() {
    let data = format!("{SAMPLE_DATA}ㄓㄨㄥㄐㄧㄤˇ 終講 -11.0\nㄐㄧㄤˇㄐㄧㄣ 槳襟 -11.0\n");
    let mut grid = sample_grid(&data, "ㄋㄧㄢˊ ㄓㄨㄥ ㄐㄧㄤˇ ㄐㄧㄣ");
    assert_eq!(values(&grid), ["年中", "獎金"]);

    for (position, value, expected) in [
        (1, "終講", &["年", "終講", "金"][..]),
        (2, "槳襟", &["年中", "槳襟"]),
        (0, "年終", &["年終", "槳襟"]),
    ] {
        assert!(choose(&mut grid, position, value));
        assert_eq!(values(&grid), expected);
    }
}

#[test]
fn candidates_are_told_apart_by_reading() {
    let data = format!("{SAMPLE_DATA}{MORE_WORDS}");
    let mut grid = sample_grid(&data, "ㄍㄠ ㄖㄜˋ ㄏㄨㄛˇ ㄧㄢˋ ㄨㄟˊ ㄒㄧㄢˇ");
    assert_eq!(values(&grid), ["高熱", "火焰", "危險"]);

    let after_first_phrase = 2;
    let kind = OverrideKind::WithHighScore;
    assert!(grid.override_candidate(after_first_phrase, "ㄏㄨㄛˇ", "🔥", kind));
    assert_eq!(values(&grid), ["高熱", "🔥", "焰", "危險"]);

    assert!(grid.override_candidate(after_first_phrase, "ㄏㄨㄛˇ-ㄧㄢˋ", "🔥", kind));
    assert_eq!(values(&grid), ["高熱", "🔥", "危險"]);
}

#[test]
fn walk_keeps_the_overridden_value_without_the_grid() {
    let mut grid = sample_grid(SAMPLE_DATA, "ㄙ");
    assert!(choose(&mut grid, 0, "司"));
    let walk = grid.walk();
    drop(grid);
    assert_eq!(walk.nodes()[0].value, "司");
}

#[test]
fn the_first_of_equally_good_paths_wins() {
    let grid = sample_grid("a 甲 -1\nb 乙 -1\nab 甲乙 -2\n", "a b");
    assert_eq!(values(&grid), ["甲乙"]);
}

#[test]
fn clearing_forgets_the_readings_and_the_cursor() {
    let mut grid = grid_of("a b c", echo);
    grid.clear();
    assert_eq!(grid.cursor(), 0);
    assert_eq!(grid.readings().len(), 0);
    assert_eq!(grid.walk().nodes().len(), 0);
    insert_all(&mut grid, "d", echo);
    assert_eq!(values(&grid), ["d"]);
}

#[test]
fn edits_in_a_long_grid_keep_every_span_of_up_to_eight_readings() {
    fn assert_complete(grid: &ReadingGrid) {
        let readings = grid.readings();
        for start in 0..readings.len() {
            let longest = MAXIMUM_SPAN_LENGTH.min(readings.len() - start);
            assert_eq!(grid.spans[start].max_length(), longest);
            for length in 1..=longest {
                let joined = readings[start..start + length].join(SEPARATOR);
                assert_eq!(reading_of(grid, start, length), joined);
            }
        }
    }

    let mut grid = grid_of("a b c d e f g h i j k l m n o p q r s t", echo);
    assert_complete(&grid);
    // Lengths 1 to 8 each have as many nodes covering a middle position.
    assert_eq!(grid.candidates_at(10).len(), 36);
    grid.set_cursor(10);
    assert!(grid.insert_reading("x", echo));
    assert_complete(&grid);
    assert!(grid.delete_after_cursor(echo));
    assert_complete(&grid);
    assert!(grid.delete_before_cursor(echo));
    assert_complete(&grid);
}

#[test]
fn readings_are_joined_by_a_separator() {
    assert_eq!(join_readings(&[] as &[&str]), "");
    assert_eq!(join_readings(&["A"]), "A");
    assert_eq!(join_readings(&["A", "B"]), "A-B");
}

#[test]
fn joined_readings_are_split_at_each_separator_outside_a_symbol_name() {
    let cases: &[(&str, &[&str])] = &[
        ("", &[]),
        ("A", &["A"]),
        ("A-B", &["A", "B"]),
        ("A-B-C", &["A", "B", "C"]),
        // Malformed, but still defined.
        ("A-B-", &["A", "B", ""]),
        ("A- B -", &["A", " B ", ""]),
        ("A -B- ", &["A ", "B", " "]),
        ("A-B ", &["A", "B "]),
        ("A-B--", &["A", "B", "", ""]),
        ("-", &["", ""]),
        // A separator after `_` is the name of a symbol.
        ("_foo_-", &["_foo_-"]),
        ("foo_-", &["foo_-"]),
        ("_foo_--_bar_-", &["_foo_-", "_bar_-"]),
        ("_foo_-_bar_-", &["_foo_-_bar_-"]),
        ("_foo_--", &["_foo_-", ""]),
        ("-_foo_-", &["", "_foo_-"]),
        ("A-_foo_--B", &["A", "_foo_-", "B"]),
        ("A-_foo_---B", &["A", "_foo_-", "", "B"]),
        ("_--_foo_-", &["_-", "_foo_-"]),
        // A symbol name may end in `__`.
        ("foo__-", &["foo__", ""]),
        ("_foo__-_bar_-", &["_foo__", "_bar_-"]),
        ("A-_foo__-B", &["A", "_foo__", "B"]),
        ("A-_foo__--B", &["A", "_foo__", "", "B"]),
        ("_foo_--_foo__-B", &["_foo_-", "_foo__", "B"]),
        ("_foo__-_foo_--B", &["_foo__", "_foo_-", "B"]),
        ("__-_foo_-", &["__", "_foo_-"]),
        ("__--_foo_-", &["__", "", "_foo_-"]),
        ("_foo_-_foo_--B", &["_foo_-_foo_-", "B"]),
    ];
    for (joined, readings) in cases {
        assert_eq!(split_readings(joined), *readings, "{joined}");
    }
}
