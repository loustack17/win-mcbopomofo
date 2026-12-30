// Based on the user override model, Copyright (c) 2017 and onwards The McBopomofo Authors, MIT License (see LICENSE.txt).

//! Remembers which word the user picked after which words, and suggests it
//! again while the memory is fresh.

use std::collections::{BTreeMap, HashMap};

use crate::reading_grid::OverrideKind;
use crate::walk::{Walk, WalkedNode};

/// A memory this faded, after 20 half-lives, is forgotten.
const DECAY_THRESHOLD: f64 = 1.0 / 1_048_576.0;
const LONGEST_OBSERVED_PHRASE: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Word {
    reading: String,
    value: String,
}

impl Word {
    fn new(reading: &str, value: &str) -> Self {
        Self {
            reading: reading.to_owned(),
            value: value.to_owned(),
        }
    }
}

/// A word and the two before it. A missing one stands for the beginning of the
/// sentence.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ObservationKey {
    anterior: Option<Word>,
    previous: Option<Word>,
    head: Word,
}

impl ObservationKey {
    /// The head counts with its top value, because a suggestion is made before
    /// the head is overridden.
    fn at(walk: &Walk, index: usize) -> Self {
        let head = &walk.nodes()[index];
        let mut context = walk.nodes()[..index]
            .iter()
            .rev()
            .take_while(|node| !node.is_symbol())
            .map(current_word);
        let previous = context.next();
        let anterior = context.next();
        Self {
            anterior,
            previous,
            head: Word::new(&head.reading, &head.top_value),
        }
    }
}

fn current_word(node: &WalkedNode) -> Word {
    Word::new(&node.reading, &node.value)
}

#[derive(Debug)]
struct Choice {
    count: usize,
    timestamp: f64,
    kind: OverrideKind,
}

#[derive(Debug, Default)]
struct Observation {
    count: usize,
    /// Ordered, so that ties go to the value first in byte order.
    choices: BTreeMap<String, Choice>,
    last_observed: u64,
}

#[derive(Debug, PartialEq)]
pub struct Suggestion<'a> {
    pub value: &'a str,
    pub kind: OverrideKind,
}

/// Holds the most recently observed keys up to its capacity.
#[derive(Debug)]
pub struct UserOverrideModel {
    capacity: usize,
    half_life: f64,
    observations: HashMap<ObservationKey, Observation>,
    observation_count: u64,
}

impl UserOverrideModel {
    pub fn new(capacity: usize, half_life_seconds: f64) -> Self {
        Self {
            capacity,
            half_life: half_life_seconds,
            observations: HashMap::new(),
            observation_count: 0,
        }
    }

    /// Learns from the override at `cursor` that turned `before` into `after`.
    pub fn observe(&mut self, before: &Walk, after: &Walk, cursor: usize, timestamp: f64) {
        if before.reading_count() != after.reading_count() {
            return;
        }
        let Some(position) = after.find_node_at(cursor) else {
            return;
        };
        let chosen = &after.nodes()[position.index];
        if chosen.length > LONGEST_OBSERVED_PHRASE {
            return;
        }
        let Some(head) = before.find_node_at(position.end - 1) else {
            return;
        };
        let head_length = before.nodes()[head.index].length;

        // Breaking a phrase up is remembered in the context of the result, and
        // must not force the parts over the phrase every time.
        let breaks_up_phrase = chosen.length == 1 && head_length > 1;
        let key = if breaks_up_phrase {
            ObservationKey::at(after, position.index)
        } else {
            ObservationKey::at(before, head.index)
        };
        // A new phrase often loses to its characters unless it is forced.
        let kind = if chosen.length > head_length {
            OverrideKind::WithHighScore
        } else {
            OverrideKind::WithTopScore
        };
        self.record(key, &chosen.value, kind, timestamp);
    }

    pub fn suggest(&self, walk: &Walk, cursor: usize, timestamp: f64) -> Option<Suggestion<'_>> {
        let position = walk.find_node_at(cursor)?;
        self.suggestion_for(&ObservationKey::at(walk, position.index), timestamp)
    }

    fn record(&mut self, key: ObservationKey, value: &str, kind: OverrideKind, timestamp: f64) {
        self.observation_count += 1;
        let observation = self.observations.entry(key).or_default();
        observation.last_observed = self.observation_count;
        observation.count += 1;
        let choice = observation
            .choices
            .entry(value.to_owned())
            .or_insert(Choice {
                count: 0,
                timestamp,
                kind,
            });
        choice.count += 1;
        choice.timestamp = timestamp;
        choice.kind = kind;
        self.forget_beyond_capacity();
    }

    fn forget_beyond_capacity(&mut self) {
        if self.observations.len() <= self.capacity {
            return;
        }
        let oldest = self
            .observations
            .iter()
            .min_by_key(|(_, observation)| observation.last_observed)
            .map(|(key, _)| key.clone());
        if let Some(oldest) = oldest {
            self.observations.remove(&oldest);
        }
    }

    fn suggestion_for(&self, key: &ObservationKey, timestamp: f64) -> Option<Suggestion<'_>> {
        let observation = self.observations.get(key)?;
        let mut best = None;
        let mut best_score = 0.0;
        for (value, choice) in &observation.choices {
            let score = self.score(choice, observation.count, timestamp);
            if score > best_score {
                best_score = score;
                best = Some(Suggestion {
                    value,
                    kind: choice.kind,
                });
            }
        }
        best
    }

    /// Balances recent but rare choices against old but frequent ones.
    #[allow(clippy::cast_precision_loss, reason = "counts stay far below 2^52")]
    fn score(&self, choice: &Choice, total_count: usize, timestamp: f64) -> f64 {
        let decay = ((timestamp - choice.timestamp) * (0.5_f64.ln() / self.half_life)).exp();
        if decay < DECAY_THRESHOLD {
            return 0.0;
        }
        choice.count as f64 / total_count as f64 * decay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading_grid::ReadingGrid;
    use crate::test_language_model::SampleModel;

    const NOW: f64 = crate::test_support::NOW.seconds();
    const CAPACITY: usize = 5;
    const HALF_LIFE: f64 = 5400.0;

    fn key(head: &str) -> ObservationKey {
        ObservationKey {
            anterior: None,
            previous: None,
            head: Word::new(head, head),
        }
    }

    fn observe(model: &mut UserOverrideModel, head: &str, value: &str, half_lives: f64) {
        let timestamp = NOW + HALF_LIFE * half_lives;
        model.record(key(head), value, OverrideKind::WithTopScore, timestamp);
    }

    fn suggested<'a>(model: &'a UserOverrideModel, head: &str, half_lives: f64) -> Option<&'a str> {
        model
            .suggestion_for(&key(head), NOW + HALF_LIFE * half_lives)
            .map(|suggestion| suggestion.value)
    }

    #[test]
    fn basic_operation() {
        let mut model = UserOverrideModel::new(CAPACITY, HALF_LIFE);
        observe(&mut model, "abc", "v", 0.0);
        for half_lives in [0.0, 1.0, 5.0, 10.0, 20.0] {
            assert_eq!(suggested(&model, "abc", half_lives), Some("v"));
        }
        // The suggestion is no longer valid after ~30 hours.
        assert_eq!(suggested(&model, "abc", 21.0), None);
    }

    #[test]
    fn fresh_versus_frequent() {
        let mut model = UserOverrideModel::new(CAPACITY, HALF_LIFE);
        for half_lives in [0.0, 1.0, 2.0, 3.0, 4.0] {
            observe(&mut model, "abc", "older", half_lives);
        }
        observe(&mut model, "abc", "newer", 5.0);
        observe(&mut model, "abc", "newer", 5.25);

        // The older value is used more often, so it is still suggested at first.
        for half_lives in [7.0, 20.0, 22.0] {
            assert_eq!(suggested(&model, "abc", half_lives), Some("older"));
        }

        // The older value has not expired, but the newer one is much fresher.
        observe(&mut model, "abc", "newer", 23.0);
        assert_eq!(suggested(&model, "abc", 23.5), Some("newer"));
        assert_eq!(suggested(&model, "abc", 25.0), Some("newer"));
        assert_eq!(suggested(&model, "abc", 45.0), None);
    }

    #[test]
    fn least_recently_observed_keys_are_forgotten() {
        let mut model = UserOverrideModel::new(2, HALF_LIFE);
        observe(&mut model, "abc", "x", 0.0);
        observe(&mut model, "def", "y", 1.0);
        observe(&mut model, "ghi", "z", 2.0);
        assert_eq!(suggested(&model, "ghi", 3.0), Some("z"));
        assert_eq!(suggested(&model, "def", 4.0), Some("y"));
        assert_eq!(suggested(&model, "abc", 5.0), None);

        observe(&mut model, "jkl", "p", 6.0);
        assert_eq!(suggested(&model, "ghi", 7.0), Some("z"));
        assert_eq!(suggested(&model, "def", 7.0), None);
    }

    const WORDS: &str = "
w 我 -3
c 他 -3
_p ， 0
a 甲 -3
a 乙 -4
a 丁 -4.5
b 丙 -3
bc 丙他 -8
d 得 -5
d 的 -6
e 鵝 -5
de 得鵝 -2
k 科 -1
l 樂 -1
m 麼 -1
n 呢 -1
klm 三字詞 -5
klmn 四字詞語 -6
h 子 -3
i 丑 -3
j 寅 -3
hij 子丑寅 -2
ij 卯辰 -6
";

    fn grid(readings: &str) -> ReadingGrid {
        let words = SampleModel::new(WORDS);
        let mut grid = ReadingGrid::default();
        for reading in readings.split_whitespace() {
            assert!(grid.insert_reading(reading, |r| words.unigrams(r)));
        }
        grid
    }

    fn choose_at(
        model: &mut UserOverrideModel,
        readings: &str,
        position: usize,
        value: &str,
        half_lives: f64,
    ) {
        let mut grid = grid(readings);
        let before = grid.walk();
        let kind = OverrideKind::WithHighScore;
        assert!(grid.override_candidate(position, "", value, kind));
        let timestamp = NOW + HALF_LIFE * half_lives;
        model.observe(&before, &grid.walk(), position, timestamp);
    }

    fn model_after_choosing(readings: &str, position: usize, value: &str) -> UserOverrideModel {
        let mut model = UserOverrideModel::new(CAPACITY, HALF_LIFE);
        choose_at(&mut model, readings, position, value, 0.0);
        model
    }

    fn suggestion_at<'a>(
        model: &'a UserOverrideModel,
        readings: &str,
        cursor: usize,
    ) -> Option<(&'a str, OverrideKind)> {
        model
            .suggest(&grid(readings).walk(), cursor, NOW)
            .map(|suggestion| (suggestion.value, suggestion.kind))
    }

    #[test]
    fn another_word_of_the_same_length_is_suggested_in_the_same_context() {
        let model = model_after_choosing("w a", 1, "乙");
        let suggested = Some(("乙", OverrideKind::WithTopScore));
        assert_eq!(suggestion_at(&model, "w a", 1), suggested);
        assert_eq!(suggestion_at(&model, "c a", 1), None);
        assert_eq!(suggestion_at(&model, "a", 0), None);
    }

    #[test]
    fn the_two_words_before_are_the_context() {
        let model = model_after_choosing("c w a", 2, "乙");
        let suggested = Some(("乙", OverrideKind::WithTopScore));
        assert_eq!(suggestion_at(&model, "c c w a", 3), suggested);
        assert_eq!(suggestion_at(&model, "w w a", 2), None);
        assert_eq!(suggestion_at(&model, "w a", 1), None);
    }

    #[test]
    fn a_word_in_the_middle_is_learned_at_its_own_position() {
        let model = model_after_choosing("w a k l", 1, "乙");
        let suggested = Some(("乙", OverrideKind::WithTopScore));
        assert_eq!(suggestion_at(&model, "w a k l", 1), suggested);
    }

    #[test]
    fn a_shorter_phrase_is_learned_in_place_of_the_longer_one() {
        let model = model_after_choosing("h i j", 2, "卯辰");
        let suggested = Some(("卯辰", OverrideKind::WithTopScore));
        assert_eq!(suggestion_at(&model, "h i j", 2), suggested);
        assert_eq!(suggestion_at(&model, "i j", 1), None);
    }

    #[test]
    fn a_longer_phrase_is_suggested_forcefully() {
        let model = model_after_choosing("b c", 1, "丙他");
        let suggested = Some(("丙他", OverrideKind::WithHighScore));
        assert_eq!(suggestion_at(&model, "b c", 1), suggested);
    }

    #[test]
    fn breaking_up_a_phrase_is_learned_in_the_context_of_the_result() {
        let model = model_after_choosing("w d e", 1, "的");
        let suggested = Some(("的", OverrideKind::WithTopScore));
        assert_eq!(suggestion_at(&model, "w d", 1), suggested);
        assert_eq!(suggestion_at(&model, "w d e", 1), None);
    }

    #[test]
    fn punctuation_counts_as_the_beginning_of_the_sentence() {
        let suggested = Some(("乙", OverrideKind::WithTopScore));

        let model = model_after_choosing("w _p a", 2, "乙");
        assert_eq!(suggestion_at(&model, "a", 0), suggested);
        assert_eq!(suggestion_at(&model, "c _p a", 2), suggested);
        assert_eq!(suggestion_at(&model, "w a", 1), None);

        let model = model_after_choosing("c _p w a", 3, "乙");
        assert_eq!(suggestion_at(&model, "w a", 1), suggested);
    }

    #[test]
    fn phrases_of_at_most_three_readings_are_learned() {
        let model = model_after_choosing("k l m", 0, "三字詞");
        let suggested = Some(("三字詞", OverrideKind::WithHighScore));
        assert_eq!(suggestion_at(&model, "k l m", 2), suggested);

        let model = model_after_choosing("k l m n", 0, "四字詞語");
        assert_eq!(model.observations.len(), 0);
    }

    #[test]
    fn frequency_and_freshness_both_count() {
        let mut model = UserOverrideModel::new(CAPACITY, HALF_LIFE);
        for (value, half_lives) in [("乙", 0.0), ("乙", 0.0), ("丁", 0.5)] {
            choose_at(&mut model, "a", 0, value, half_lives);
        }
        let timestamp = NOW + HALF_LIFE * 0.5;
        let walk = grid("a").walk();
        let value = |model: &UserOverrideModel, timestamp| {
            model
                .suggest(&walk, 0, timestamp)
                .map(|suggestion| suggestion.value.to_owned())
        };
        assert_eq!(value(&model, timestamp).as_deref(), Some("乙"));

        choose_at(&mut model, "a", 0, "丁", 1.5);
        let timestamp = NOW + HALF_LIFE * 1.5;
        assert_eq!(value(&model, timestamp).as_deref(), Some("丁"));
    }

    #[test]
    fn a_fresh_rare_choice_beats_a_faded_frequent_one() {
        let mut model = UserOverrideModel::new(CAPACITY, HALF_LIFE);
        for (value, half_lives) in [("older", 0.0), ("older", 0.0), ("newer", 1.5)] {
            observe(&mut model, "abc", value, half_lives);
        }
        assert_eq!(suggested(&model, "abc", 3.0), Some("newer"));
    }

    #[test]
    fn observing_a_key_again_keeps_it() {
        let mut model = UserOverrideModel::new(CAPACITY, HALF_LIFE);
        let heads = ["a", "b", "c", "d", "e", "a", "f", "g", "h", "i"];
        for head in heads {
            observe(&mut model, head, "v", 0.0);
        }
        let kept: Vec<&str> = heads[..5]
            .iter()
            .chain(&heads[6..])
            .copied()
            .filter(|head| suggested(&model, head, 0.0).is_some())
            .collect();
        assert_eq!(kept, ["a", "f", "g", "h", "i"]);
    }
}
