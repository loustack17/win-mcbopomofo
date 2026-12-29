// Based on Gramambular 2, Copyright (c) 2022 and onwards Lukhnos Liu, MIT License (see LICENSE.txt).

//! The readings being composed and every word the dictionary offers for them.
//! A walk picks the most likely words.

use std::cmp::{Ordering, Reverse};

use crate::dictionary::Unigram;
use crate::walk::{Walk, WalkedNode};

const MAXIMUM_SPAN_LENGTH: usize = 8;
const SEPARATOR: &str = "-";
/// Positive rather than zero, so that two adjacent overridden words beat a
/// phrase that overlaps the second of them.
const OVERRIDING_SCORE: f64 = 42.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum OverrideKind {
    /// The walk almost always goes through the node.
    WithHighScore,
    /// The value takes the score of the top unigram, so that other words can
    /// still win.
    WithTopScore,
}

/// The reading of a word of several syllables.
pub fn join_readings(readings: &[impl AsRef<str>]) -> String {
    let readings: Vec<&str> = readings.iter().map(AsRef::as_ref).collect();
    readings.join(SEPARATOR)
}

/// A `-` right after a single `_` belongs to the name of a symbol, as in
/// `_punctuation_-`.
pub fn split_readings(joined: &str) -> Vec<&str> {
    if joined.is_empty() {
        return Vec::new();
    }
    let mut readings = Vec::new();
    let mut start = 0;
    for (end, _) in joined.match_indices(SEPARATOR) {
        let before = &joined[..end];
        if before.ends_with('_') && !before.ends_with("__") {
            continue;
        }
        readings.push(&joined[start..end]);
        start = end + SEPARATOR.len();
    }
    readings.push(&joined[start..]);
    readings
}

#[derive(Clone, Copy, Debug)]
pub struct Candidate<'a> {
    pub reading: &'a str,
    pub value: &'a str,
    pub raw_value: &'a str,
}

/// The words for one reading, which may join several syllables.
#[derive(Debug)]
struct Node {
    reading: String,
    /// Never empty, best first.
    unigrams: Vec<Unigram>,
    selected: usize,
    override_kind: Option<OverrideKind>,
}

impl Node {
    fn new(reading: String, mut unigrams: Vec<Unigram>) -> Option<Self> {
        if unigrams.is_empty() {
            return None;
        }
        unigrams.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(Ordering::Equal));
        Some(Self {
            reading,
            unigrams,
            selected: 0,
            override_kind: None,
        })
    }

    fn value(&self) -> &str {
        &self.unigrams[self.selected].value
    }

    fn score(&self) -> f64 {
        match self.override_kind {
            Some(OverrideKind::WithHighScore) => OVERRIDING_SCORE,
            Some(OverrideKind::WithTopScore) => self.unigrams[0].score,
            None => self.unigrams[self.selected].score,
        }
    }

    fn select(&mut self, value: &str, kind: OverrideKind) -> bool {
        let Some(index) = self.unigrams.iter().position(|u| u.value == value) else {
            return false;
        };
        self.selected = index;
        self.override_kind = Some(kind);
        true
    }

    fn reset(&mut self) {
        self.selected = 0;
        self.override_kind = None;
    }

    fn walked(&self, length: usize) -> WalkedNode {
        WalkedNode {
            reading: self.reading.clone(),
            value: self.value().to_owned(),
            top_value: self.unigrams[0].value.clone(),
            score: self.unigrams[self.selected].score,
            length,
            is_overridden: self.override_kind.is_some(),
        }
    }
}

/// The nodes that start at one position, by length.
#[derive(Debug, Default)]
struct Span([Option<Node>; MAXIMUM_SPAN_LENGTH]);

impl Span {
    fn node(&self, length: usize) -> Option<&Node> {
        self.0[length - 1].as_ref()
    }

    fn node_mut(&mut self, length: usize) -> Option<&mut Node> {
        self.0[length - 1].as_mut()
    }

    fn set_node(&mut self, length: usize, node: Node) {
        self.0[length - 1] = Some(node);
    }

    fn max_length(&self) -> usize {
        self.0
            .iter()
            .rposition(Option::is_some)
            .map_or(0, |i| i + 1)
    }

    fn remove_nodes_longer_than(&mut self, length: usize) {
        self.0.iter_mut().skip(length).for_each(|slot| *slot = None);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct NodeId {
    start: usize,
    length: usize,
}

#[derive(Debug, Default)]
pub struct ReadingGrid {
    readings: Vec<String>,
    /// One for each reading.
    spans: Vec<Span>,
    cursor: usize,
}

impl ReadingGrid {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn readings(&self) -> &[String] {
        &self.readings
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn set_cursor(&mut self, cursor: usize) {
        self.cursor = cursor.min(self.readings.len());
    }

    /// Refuses a reading that has no words.
    pub fn insert_reading(
        &mut self,
        reading: &str,
        mut unigrams_of: impl FnMut(&str) -> Vec<Unigram>,
    ) -> bool {
        if reading.is_empty() || reading == SEPARATOR {
            return false;
        }
        let Some(node) = Node::new(reading.to_owned(), unigrams_of(reading)) else {
            return false;
        };
        let position = self.cursor;
        self.readings.insert(position, reading.to_owned());
        self.spans.insert(position, Span::default());
        self.remove_nodes_crossing(position);
        self.spans[position].set_node(1, node);
        self.add_missing_nodes(position, position + 1, unigrams_of);
        self.cursor += 1;
        true
    }

    /// Offers one more word for the reading at `position` alone, unless it has
    /// one with that value.
    pub fn add_unigram(&mut self, position: usize, unigram: Unigram) {
        if let Some(node) = self
            .spans
            .get_mut(position)
            .and_then(|span| span.node_mut(1))
            && node.unigrams.iter().all(|u| u.value != unigram.value)
        {
            node.unigrams.push(unigram);
        }
    }

    pub fn delete_before_cursor(&mut self, unigrams_of: impl FnMut(&str) -> Vec<Unigram>) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.delete_after_cursor(unigrams_of)
    }

    pub fn delete_after_cursor(&mut self, unigrams_of: impl FnMut(&str) -> Vec<Unigram>) -> bool {
        let position = self.cursor;
        if position == self.readings.len() {
            return false;
        }
        self.readings.remove(position);
        self.spans.remove(position);
        self.remove_nodes_crossing(position);
        self.add_missing_nodes(position, position, unigrams_of);
        true
    }

    /// Removes the nodes that start before `position` and reach beyond it.
    fn remove_nodes_crossing(&mut self, position: usize) {
        let first_start = first_start_reaching(position);
        for (start, span) in (first_start..).zip(&mut self.spans[first_start..position]) {
            span.remove_nodes_longer_than(position - start);
        }
    }

    /// Looks up the readings that start before `end_start` and reach beyond
    /// `position`. Nodes elsewhere keep their words and overrides.
    fn add_missing_nodes(
        &mut self,
        position: usize,
        end_start: usize,
        mut unigrams_of: impl FnMut(&str) -> Vec<Unigram>,
    ) {
        for start in first_start_reaching(position)..end_start.min(self.readings.len()) {
            let longest = MAXIMUM_SPAN_LENGTH.min(self.readings.len() - start);
            for length in position - start + 1..=longest {
                if self.spans[start].node(length).is_some() {
                    continue;
                }
                let reading = join_readings(&self.readings[start..start + length]);
                let unigrams = unigrams_of(&reading);
                if let Some(node) = Node::new(reading, unigrams) {
                    self.spans[start].set_node(length, node);
                }
            }
        }
    }

    /// The nodes covering a position: those starting there by length, then
    /// those starting earlier from left to right.
    fn nodes_covering(&self, position: usize) -> Vec<NodeId> {
        if position >= self.spans.len() {
            return Vec::new();
        }
        let starting_here = std::iter::once((position, 1));
        let starting_earlier =
            (first_start_reaching(position)..position).map(|start| (start, position - start + 1));
        starting_here
            .chain(starting_earlier)
            .flat_map(|(start, shortest)| {
                (shortest..=self.spans[start].max_length())
                    .map(move |length| NodeId { start, length })
            })
            .filter(|&id| self.node(id).is_some())
            .collect()
    }

    fn node(&self, id: NodeId) -> Option<&Node> {
        self.spans[id.start].node(id.length)
    }

    /// The end of the readings stands for the last one.
    fn reading_position(&self, position: usize) -> Option<usize> {
        match position.cmp(&self.readings.len()) {
            Ordering::Less => Some(position),
            Ordering::Equal => position.checked_sub(1),
            Ordering::Greater => None,
        }
    }

    /// The words of longer readings come first.
    pub fn candidates_at(&self, position: usize) -> Vec<Candidate<'_>> {
        let Some(position) = self.reading_position(position) else {
            return Vec::new();
        };
        let mut ids = self.nodes_covering(position);
        ids.sort_by_key(|id| Reverse(id.length));
        ids.into_iter()
            .filter_map(|id| self.node(id))
            .flat_map(|node| {
                node.unigrams.iter().map(|unigram| Candidate {
                    reading: &node.reading,
                    value: &unigram.value,
                    raw_value: &unigram.raw_value,
                })
            })
            .collect()
    }

    /// Selects `value` in a node covering `position` and resets every node that
    /// overlaps it. An empty `reading` matches any node.
    pub fn override_candidate(
        &mut self,
        position: usize,
        reading: &str,
        value: &str,
        kind: OverrideKind,
    ) -> bool {
        let Some(position) = self.reading_position(position) else {
            return false;
        };
        for id in self.nodes_covering(position) {
            if let Some(node) = self.spans[id.start].node_mut(id.length)
                && (reading.is_empty() || node.reading == reading)
                && node.select(value, kind)
            {
                self.reset_nodes_overlapping(id);
                return true;
            }
        }
        false
    }

    fn reset_nodes_overlapping(&mut self, kept: NodeId) {
        for position in kept.start..kept.start + kept.length {
            for id in self.nodes_covering(position) {
                if id != kept
                    && let Some(node) = self.spans[id.start].node_mut(id.length)
                {
                    node.reset();
                }
            }
        }
    }

    /// The path through the nodes with the highest total score.
    pub fn walk(&self) -> Walk {
        let last_nodes = self.best_last_nodes();
        let mut nodes = Vec::new();
        let mut end = self.spans.len();
        while let Some(id) = last_nodes[end] {
            nodes.extend(self.node(id).map(|node| node.walked(id.length)));
            end = id.start;
        }
        nodes.reverse();
        Walk::new(nodes)
    }

    /// The last node of the best path to each position (Viterbi). The first of
    /// equally good paths wins.
    fn best_last_nodes(&self) -> Vec<Option<NodeId>> {
        let mut best_scores = vec![f64::NEG_INFINITY; self.spans.len() + 1];
        let mut last_nodes = vec![None; self.spans.len() + 1];
        best_scores[0] = 0.0;
        for (start, span) in self.spans.iter().enumerate() {
            for length in 1..=span.max_length() {
                let Some(node) = span.node(length) else {
                    continue;
                };
                let score = best_scores[start] + node.score();
                if score > best_scores[start + length] {
                    best_scores[start + length] = score;
                    last_nodes[start + length] = Some(NodeId { start, length });
                }
            }
        }
        last_nodes
    }
}

fn first_start_reaching(position: usize) -> usize {
    position.saturating_sub(MAXIMUM_SPAN_LENGTH - 1)
}

#[cfg(test)]
#[path = "reading_grid_tests.rs"]
mod tests;
