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

// Receives text that is only valid during the call.
struct McbTextReceiver {
  void (*receive)(void* context, McbUtf8Slice text);
  void* context;
};

bool mcb_expand_macro(McbUtf8Slice text, McbTextReceiver receiver);

struct McbTextConverter {
  void (*convert)(void* context, McbUtf8Slice text, McbTextReceiver output);
  void* context;
};

struct McbUnigramReceiver {
  void (*receive)(void* context, McbUtf8Slice value, double score,
                  McbUtf8Slice rawValue);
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

// Receives one candidate, only valid during the call.
struct McbCandidateReceiver {
  void (*receive)(void* context, McbUtf8Slice reading, McbUtf8Slice value,
                  McbUtf8Slice rawValue);
  void* context;
};

// The text being composed: the unfinished reading, the readings around it, and
// their words. Positions and cursors count readings.
void* mcb_composition_new();
void mcb_composition_free(void* composition);
void mcb_composition_set_layout(void* composition, McbKeyboardLayout layout);
void mcb_composition_set_selects_after_cursor(void* composition,
                                              bool selectsAfterCursor);
// An empty path keeps the usage counts in memory only.
void mcb_composition_set_usage_path(void* composition, McbUtf8Slice path);

bool mcb_composition_accepts_key(const void* composition, char key);
// Returns false, changing nothing, when the key is not accepted.
bool mcb_composition_push_key(void* composition, char key);
void mcb_composition_reading_backspace(void* composition);
void mcb_composition_clear_reading(void* composition);
McbReadingState mcb_composition_reading_state(const void* composition);

struct McbPosition {
  size_t length;  // The number of readings.
  size_t cursor;
};

McbPosition mcb_composition_position(const void* composition);
size_t mcb_composition_candidate_position(const void* composition,
                                          size_t cursor);
void mcb_composition_clear(void* composition);

// Returns false when the dictionary has no word for the reading.
bool mcb_composition_compose_reading(void* composition, const void* dictionary,
                                     bool applyMemory);
void mcb_composition_insert(void* composition, const void* dictionary,
                            McbUtf8Slice reading);
void mcb_composition_insert_with_value(void* composition,
                                       const void* dictionary,
                                       McbUtf8Slice reading,
                                       McbUtf8Slice value);

enum McbDeletion { kMcbDeleteBeforeCursor, kMcbDeleteAfterCursor };

bool mcb_composition_delete(void* composition, const void* dictionary,
                            McbDeletion deletion);
void mcb_composition_delete_candidate_reading(void* composition,
                                              const void* dictionary);

enum McbCursorMove {
  kMcbCursorLeft,
  kMcbCursorRight,
  kMcbCursorHome,
  kMcbCursorEnd,
};

// A cursor beyond the end moves to the end.
void mcb_composition_set_cursor(void* composition, size_t cursor);
bool mcb_composition_move_cursor(void* composition, McbCursorMove movement);
void mcb_composition_step_back_to_candidates(void* composition);

struct McbComposedText {
  McbUtf8Slice text;
  size_t cursor;  // In bytes.
  // Both empty when the cursor is not between readings.
  McbUtf8Slice readingBefore;
  McbUtf8Slice readingAfter;
  bool isAnnotated;
  McbAnnotationFlags annotation;
};

struct McbComposedReceiver {
  void (*receive)(void* context, McbComposedText composed);
  void* context;
};

// The annotator may be null.
void mcb_composition_text(const void* composition, bool annotationEnabled,
                          const void* annotator, McbComposedReceiver receiver);

enum McbMarkingStatus {
  kMcbMarkingUnavailableWithFontAnnotation,
  kMcbMarkingTooShort,
  kMcbMarkingTooLong,
  kMcbMarkingAlreadyExists,
  kMcbMarkingAddable,
};

struct McbMarking {
  McbUtf8Slice text;
  size_t cursor;  // In bytes.
  McbUtf8Slice head;
  McbUtf8Slice marked;
  McbUtf8Slice tail;
  McbUtf8Slice reading;        // Joined by '-', as a user phrase is stored.
  McbUtf8Slice spokenReading;  // Separated by spaces, to be shown.
  McbMarkingStatus status;
  // The fewest or most readings, for a marking that is too short or long.
  size_t readingLimit;
};

struct McbMarkingReceiver {
  void (*receive)(void* context, McbMarking marking);
  void* context;
};

// Marks the readings between begin and the cursor. The annotator may be null.
void mcb_composition_marking(const void* composition, const void* dictionary,
                             size_t begin, bool annotationEnabled,
                             const void* annotator,
                             McbMarkingReceiver receiver);

enum McbOutputForm {
  kMcbOutputReadings,
  kMcbOutputHtmlRuby,
  kMcbOutputHanyuPinyin,
  kMcbOutputBrailleUnicode,
  kMcbOutputBrailleAscii,
};

void mcb_composition_output(const void* composition, McbOutputForm form,
                            McbTextReceiver receiver);

void mcb_composition_candidates(const void* composition, bool orderedByUsage,
                                McbCandidateReceiver receiver);
// The cursor moves past the chosen word, or else to cursor.
void mcb_composition_choose(void* composition, McbUtf8Slice reading,
                            McbUtf8Slice value, size_t cursor,
                            bool movePastWord);
// Returns false when the count could not be saved.
bool mcb_composition_record_selection(void* composition, McbUtf8Slice reading,
                                      McbUtf8Slice value,
                                      McbUtf8Slice rawValue);
bool mcb_composition_cycle_candidate(void* composition, bool backwards,
                                     bool orderedByUsage);
bool mcb_composition_has_alternatives_before_cursor(const void* composition,
                                                    McbUtf8Slice reading);

enum McbPrefixSearch {
  kMcbNoWordBeforeCursor,
  kMcbNothingContinues,
  kMcbPrefixFound,
};

struct McbPrefixReceiver {
  void (*receive)(void* context, size_t position, McbUtf8Slice reading,
                  McbUtf8Slice value);
  void* context;
};

// Calls the receiver when a prefix of associated phrases is found.
McbPrefixSearch mcb_composition_prefix_before_cursor(
    const void* composition, const void* dictionary,
    McbPrefixReceiver receiver);
// The associated phrases that begin with the prefix.
void mcb_completions(const void* dictionary, McbUtf8Slice reading,
                     McbUtf8Slice value, McbCandidateReceiver receiver);
// What follows the prefix in the associated phrases that begin with it.
void mcb_completion_endings(const void* dictionary, McbUtf8Slice reading,
                            McbUtf8Slice value, McbCandidateReceiver receiver);
void mcb_composition_insert_completion(
    void* composition, const void* dictionary, size_t position,
    McbUtf8Slice prefixReading, McbUtf8Slice prefixValue, McbUtf8Slice reading,
    McbUtf8Slice value);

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
