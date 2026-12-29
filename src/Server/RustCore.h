// Copyright (c) 2024 and onwards The McBopomofo Authors.
//
// Permission is hereby granted, free of charge, to any person
// obtaining a copy of this software and associated documentation
// files (the "Software"), to deal in the Software without
// restriction, including without limitation the rights to use,
// copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the
// Software is furnished to do so, subject to the following
// conditions:
//
// The above copyright notice and this permission notice shall be
// included in all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
// EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
// OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
// NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
// HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
// WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
// FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
// OTHER DEALINGS IN THE SOFTWARE.
#ifndef SRC_RUSTCORE_H_
#define SRC_RUSTCORE_H_

#include <cstddef>
#include <string>
#include <vector>

// Functions implemented in Rust. Keep in sync with rust/src/ffi.rs.
extern "C" {

struct McbUtf8Slice {
  const char* data;
  size_t length;
};

void* mcb_candidate_usage_new(McbUtf8Slice path);
void mcb_candidate_usage_free(void* usage);
bool mcb_candidate_usage_record(void* usage, McbUtf8Slice reading,
                                McbUtf8Slice value);
size_t mcb_candidate_usage_weight(const void* usage, McbUtf8Slice reading,
                                  McbUtf8Slice value);

// Receives text that is only valid during the call.
struct McbTextReceiver {
  void (*receive)(void* context, McbUtf8Slice text);
  void* context;
};

bool mcb_expand_macro(McbUtf8Slice text, McbTextReceiver receiver);
void mcb_bopomofo_to_braille(McbUtf8Slice text, bool ascii,
                             McbTextReceiver receiver);

struct McbTextConverter {
  void (*convert)(void* context, McbUtf8Slice text, McbTextReceiver output);
  void* context;
};

struct McbUnigramReceiver {
  void (*receive)(void* context, McbUtf8Slice value, double score,
                  McbUtf8Slice rawValue);
  void* context;
};

struct McbPhraseReceiver {
  void (*receive)(void* context, McbUtf8Slice value,
                  const McbUtf8Slice* readings, size_t readingCount);
  void* context;
};

enum McbDictionaryData {
  kMcbModel,
  kMcbAssociatedPhrases,
  kMcbUserPhrases,
  kMcbExcludedPhrases,
  kMcbReplacements,
};

void* mcb_dictionary_new();
void mcb_dictionary_free(void* dictionary);
void mcb_dictionary_load_file(void* dictionary, McbDictionaryData data,
                              McbUtf8Slice path);
void mcb_dictionary_load_data(void* dictionary, McbDictionaryData data,
                              McbUtf8Slice text);
bool mcb_dictionary_is_model_loaded(const void* dictionary);
void mcb_dictionary_set_replacement_enabled(void* dictionary, bool enabled);
bool mcb_dictionary_is_replacement_enabled(const void* dictionary);
void mcb_dictionary_set_converter_enabled(void* dictionary, bool enabled);
void mcb_dictionary_set_converter(void* dictionary, McbTextConverter converter);
void mcb_dictionary_unigrams(const void* dictionary, McbUtf8Slice reading,
                             McbUnigramReceiver receiver);
bool mcb_dictionary_has_unigrams(const void* dictionary, McbUtf8Slice reading);
void mcb_dictionary_associated_phrases(const void* dictionary,
                                       McbUtf8Slice value,
                                       const McbUtf8Slice* readings,
                                       size_t readingCount,
                                       McbPhraseReceiver receiver);

enum McbInputMode {
  kMcbBig5Input,
  kMcbNumberInput,
  kMcbIcuTransformInput,
};

enum McbModeOutcome {
  kMcbModeNotHandled,
  kMcbModeRefused,
  kMcbModeChanged,
  kMcbModeCommitted,
  kMcbModeFailed,
  kMcbModeLeft,
};

// text receives the new typed text or the committed text, and candidates one
// call for each candidate of the new text.
McbModeOutcome mcb_input_mode_press(McbInputMode mode, const void* dictionary,
                                    McbUtf8Slice typed, size_t shownCandidates,
                                    char key, McbTextReceiver text,
                                    McbTextReceiver candidates);

enum McbAnnotationDatabase {
  kMcbPuaDatabase,
  kMcbVariantsDatabase,
};

struct McbAnnotationFlags {
  bool hasVariantSelector;
  bool hasPua;
};

void* mcb_annotator_new();
void mcb_annotator_free(void* annotator);
bool mcb_annotator_load_file(void* annotator, McbAnnotationDatabase database,
                             McbUtf8Slice path);
bool mcb_annotator_load_data(void* annotator, McbAnnotationDatabase database,
                             McbUtf8Slice text);
bool mcb_annotator_is_loaded(const void* annotator);
McbAnnotationFlags mcb_annotator_annotate(const void* annotator,
                                          McbUtf8Slice character,
                                          McbUtf8Slice reading,
                                          McbTextReceiver receiver);

enum McbKeyboardLayout {
  kMcbLayoutStandard,
  kMcbLayoutETen,
  kMcbLayoutHsu,
  kMcbLayoutETen26,
  kMcbLayoutIBM,
  kMcbLayoutHanyuPinyin,
};

// Describes the syllable of an unfinished reading.
struct McbReadingState {
  bool isEmpty;
  bool hasTone;
  bool hasToneOnly;
};

// Starts on the Standard layout.
void* mcb_reading_new();
void mcb_reading_free(void* reading);
void mcb_reading_set_layout(void* reading, McbKeyboardLayout layout);
bool mcb_reading_accepts(const void* reading, char key);
// Returns false, changing nothing, when the key is not accepted.
bool mcb_reading_push(void* reading, char key);
void mcb_reading_backspace(void* reading);
void mcb_reading_clear(void* reading);
McbReadingState mcb_reading_state(const void* reading);
void mcb_reading_display_text(const void* reading, McbTextReceiver receiver);
void mcb_reading_syllable(const void* reading, McbTextReceiver receiver);
// The syllables of the reading are joined by '-'.
void mcb_bopomofo_to_pinyin(McbUtf8Slice reading, McbTextReceiver receiver);

// Receives one candidate of a reading, only valid during the call.
struct McbCandidateReceiver {
  void (*receive)(void* context, McbUtf8Slice reading, McbUtf8Slice value,
                  McbUtf8Slice rawValue);
  void* context;
};

enum McbOverrideKind {
  kMcbOverrideWithHighScore,
  kMcbOverrideWithTopScore,
};

// Positions and cursors count readings.
void* mcb_grid_new();
void mcb_grid_free(void* grid);
void mcb_grid_clear(void* grid);
size_t mcb_grid_length(const void* grid);
size_t mcb_grid_cursor(const void* grid);
// A cursor beyond the end moves to the end.
void mcb_grid_set_cursor(void* grid, size_t cursor);
bool mcb_grid_insert_reading(void* grid, const void* dictionary,
                             McbUtf8Slice reading);
bool mcb_grid_delete_before_cursor(void* grid, const void* dictionary);
bool mcb_grid_delete_after_cursor(void* grid, const void* dictionary);
// Calls the receiver once for each reading.
void mcb_grid_readings(const void* grid, McbTextReceiver receiver);
void mcb_grid_candidates(const void* grid, size_t position,
                         McbCandidateReceiver receiver);
// An empty reading matches any node.
bool mcb_grid_override(void* grid, size_t position, McbUtf8Slice reading,
                       McbUtf8Slice value, McbOverrideKind kind);

// A walk is a snapshot, which later changes of the grid do not affect.
void* mcb_grid_walk(const void* grid);
void mcb_walk_free(void* walk);

struct McbWalkedNode {
  McbUtf8Slice reading;
  McbUtf8Slice value;
  double score;
  size_t length;
  bool isOverridden;
};

struct McbWalkedNodeReceiver {
  void (*receive)(void* context, McbWalkedNode node);
  void* context;
};

void mcb_walk_nodes(const void* walk, McbWalkedNodeReceiver receiver);

struct McbNodePosition {
  bool found;
  size_t index;
  size_t end;  // The cursor position right after the node.
};

McbNodePosition mcb_walk_find_node(const void* walk, size_t cursor);

enum McbSuggestion {
  kMcbNoSuggestion,
  kMcbSuggestWithHighScore,
  kMcbSuggestWithTopScore,
};

void* mcb_user_override_new(size_t capacity, double halfLifeSeconds);
void mcb_user_override_free(void* model);
void mcb_user_override_observe(void* model, const void* walkBefore,
                               const void* walkAfter, size_t cursor,
                               double timestamp);
McbSuggestion mcb_user_override_suggest(const void* model, const void* walk,
                                        size_t cursor, double timestamp,
                                        McbTextReceiver value);

}  // extern "C"

namespace McBopomofo {

inline McbUtf8Slice ToSlice(const std::string& text) {
  return {text.data(), text.size()};
}

inline McbTextReceiver AppendTo(std::string& output) {
  return {[](void* context, McbUtf8Slice text) {
            static_cast<std::string*>(context)->append(text.data, text.length);
          },
          &output};
}

inline McbTextReceiver AppendTo(std::vector<std::string>& output) {
  return {[](void* context, McbUtf8Slice text) {
            static_cast<std::vector<std::string>*>(context)->emplace_back(
                text.data, text.length);
          },
          &output};
}

}  // namespace McBopomofo

#endif  // SRC_RUSTCORE_H_
