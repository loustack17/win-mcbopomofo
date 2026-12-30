// Based on Gramambular 2, Copyright (c) 2022 and onwards Lukhnos Liu, MIT License (see LICENSE.txt).

//! The most likely words for the readings, as they were when the grid was
//! walked.

use crate::punctuation::is_symbol_reading;

#[derive(Debug)]
pub struct WalkedNode {
    pub reading: String,
    pub value: String,
    /// The value the dictionary ranks first, whatever was selected.
    pub top_value: String,
    /// The dictionary score of `value`.
    pub score: f64,
    /// The number of readings.
    pub length: usize,
    pub is_overridden: bool,
}

impl WalkedNode {
    pub fn is_symbol(&self) -> bool {
        is_symbol_reading(&self.reading)
    }

    /// Whether each reading can be told which character of the value is its own.
    pub fn has_character_per_reading(&self) -> bool {
        self.value.chars().count() == self.length
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodePosition {
    pub index: usize,
    /// The cursor position right before the node.
    pub start: usize,
    /// The cursor position right after the node.
    pub end: usize,
}

#[derive(Debug, Default)]
pub struct Walk {
    nodes: Vec<WalkedNode>,
    reading_count: usize,
}

impl Walk {
    pub fn new(nodes: Vec<WalkedNode>) -> Self {
        let reading_count = nodes.iter().map(|node| node.length).sum();
        Self {
            nodes,
            reading_count,
        }
    }

    pub fn nodes(&self) -> &[WalkedNode] {
        &self.nodes
    }

    pub fn reading_count(&self) -> usize {
        self.reading_count
    }

    pub fn node_at(&self, cursor: usize) -> Option<(&WalkedNode, NodePosition)> {
        let position = self.find_node_at(cursor)?;
        Some((&self.nodes[position.index], position))
    }

    /// The node holding the reading after `cursor`. A cursor at the end, or one
    /// reading before it, selects the last node.
    pub fn find_node_at(&self, cursor: usize) -> Option<NodePosition> {
        if self.nodes.is_empty() || cursor > self.reading_count {
            return None;
        }
        if cursor > 0 && cursor >= self.reading_count - 1 {
            let last = self.nodes.len() - 1;
            return Some(NodePosition {
                index: last,
                start: self.reading_count - self.nodes[last].length,
                end: self.reading_count,
            });
        }
        let mut end = 0;
        self.nodes.iter().enumerate().find_map(|(index, node)| {
            let start = end;
            end += node.length;
            (end > cursor).then_some(NodePosition { index, start, end })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk_of(lengths: &[usize]) -> Walk {
        let node = |&length: &usize| WalkedNode {
            reading: String::new(),
            value: String::new(),
            top_value: String::new(),
            score: 0.0,
            length,
            is_overridden: false,
        };
        Walk::new(lengths.iter().map(node).collect())
    }

    fn found(walk: &Walk, cursor: usize) -> Option<(usize, usize)> {
        walk.find_node_at(cursor)
            .map(|position| (position.index, position.end))
    }

    #[test]
    fn finds_the_node_at_a_cursor() {
        let walk = walk_of(&[2, 3, 1]);
        assert_eq!(found(&walk, 0), Some((0, 2)));
        assert_eq!(found(&walk, 1), Some((0, 2)));
        assert_eq!(found(&walk, 2), Some((1, 5)));
        assert_eq!(found(&walk, 4), Some((1, 5)));
        assert_eq!(found(&walk, 5), Some((2, 6)));
        assert_eq!(found(&walk, 6), Some((2, 6)));
        assert_eq!(found(&walk, 7), None);
        assert_eq!(found(&walk_of(&[]), 0), None);
    }

    #[test]
    fn the_start_wins_over_the_last_node_in_a_short_walk() {
        let walk = walk_of(&[1]);
        assert_eq!(found(&walk, 0), Some((0, 1)));
        assert_eq!(found(&walk, 1), Some((0, 1)));
    }
}
