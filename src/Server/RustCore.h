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
#include <cstdint>
#include <memory>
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

struct McbTextConverter {
  void (*convert)(void* context, McbUtf8Slice text, McbTextReceiver output);
  void* context;
};

enum McbLogLevel {
  kMcbLogError,
  kMcbLogInfo,
  kMcbLogWarn,
  kMcbLogDebug,
};

bool mcb_log_is_enabled();
void mcb_log_set_enabled(bool enabled);
void mcb_log_write(McbLogLevel level, McbUtf8Slice message);
void mcb_log_path(McbTextReceiver receiver);

// The dictionaries of the data directory together with the user's files. An
// empty user directory keeps no user files.
void* mcb_language_data_new(McbUtf8Slice dataDirectory,
                            McbUtf8Slice userDirectory);
void mcb_language_data_free(void* data);
void mcb_language_data_load_model(void* data, McbUtf8Slice path);
bool mcb_language_data_is_model_loaded(const void* data);
void mcb_language_data_reload_user_files(void* data);
void mcb_language_data_set_converter(void* data, McbTextConverter converter);

enum McbKeyboardLayout {
  kMcbLayoutStandard,
  kMcbLayoutETen,
  kMcbLayoutHsu,
  kMcbLayoutETen26,
  kMcbLayoutIBM,
  kMcbLayoutHanyuPinyin,
};

// Mirrors McBopomofo::Key. A shifted letter or symbol is its own character,
// without shift; a key without a character has the character 0.
enum McbKeyName {
  kMcbKeyOther,
  kMcbKeyLeft,
  kMcbKeyRight,
  kMcbKeyUp,
  kMcbKeyDown,
  kMcbKeyHome,
  kMcbKeyEnd,
  kMcbKeyPageUp,
  kMcbKeyPageDown,
};

struct McbKey {
  char character;
  McbKeyName name;
  bool shift;
  bool ctrl;
  bool fromNumberPad;
};

enum McbTypingMode { kMcbMcBopomofo, kMcbPlainBopomofo };

enum McbCtrlEnter {
  kMcbCtrlEnterDisabled,
  kMcbCtrlEnterReadings,
  kMcbCtrlEnterHtmlRuby,
  kMcbCtrlEnterHanyuPinyin,
  kMcbCtrlEnterBrailleUnicode,
  kMcbCtrlEnterBrailleAscii,
};

enum McbSelectionAction {
  kMcbSelectionActionNone,
  kMcbSelectionActionJk,
  kMcbSelectionActionHl,
};

enum McbSelectionKeys {
  kMcbKeysDigits,
  kMcbKeysHomeRow,
  kMcbKeysBottomRow,
};

// Everything the settings file holds. Start from mcb_settings_default, and give
// the enums only the values named above.
struct McbSettings {
  McbTypingMode typingMode;
  McbKeyboardLayout layout;
  bool selectsAfterCursor;
  bool movesCursorAfterSelection;
  bool composesUppercaseLetters;
  bool escapeClearsAll;
  bool shiftEnterOffersPhrases;
  McbCtrlEnter ctrlEnter;
  bool offersAssociatedPhrases;
  bool halfWidthPunctuation;
  bool repeatedPunctuationCycles;
  bool spaceChoosesCandidates;
  bool ordersByUsage;
  bool fontAnnotation;
  McbSelectionKeys selectionKeys;
  size_t pageSize;
  McbSelectionAction selectionAction;
  bool verticalWindow;
  int32_t candidateFontSize;
  bool beepOnError;
  bool shiftToggleOpenClose;
  bool serverLogging;
  bool chineseConversion;
};

McbSettings mcb_settings_default();
McbUtf8Slice mcb_selection_keys(McbSelectionKeys keys);

// The settings file of the user directory. An empty directory keeps no file.
void* mcb_settings_file_new(McbUtf8Slice userDirectory);
void mcb_settings_file_free(void* file);
// Returns false, filling in the settings of the last successful read, if the
// file cannot be read.
bool mcb_settings_file_read(void* file, McbSettings* settings);
// Changes only what differs from the file. Returns false if it cannot be saved.
bool mcb_settings_file_write(void* file, const McbSettings* settings);
bool mcb_settings_file_has_changed(const void* file);

// Templates in which %s and %d stand for what is filled in.
struct McbMessages {
  McbUtf8Slice cursorBetweenSyllables;
  McbUtf8Slice syllablesRequired;
  McbUtf8Slice syllablesMaximum;
  McbUtf8Slice phraseAlreadyExists;
  McbUtf8Slice pressEnterToAdd;
  McbUtf8Slice markingUnavailable;
  McbUtf8Slice fontAnnotation;
  McbUtf8Slice fontAnnotationAdvanced;
  McbUtf8Slice boost;
  McbUtf8Slice exclude;
  McbUtf8Slice cancel;
  McbUtf8Slice boostPrompt;
  McbUtf8Slice excludePrompt;
};

enum McbEffectKind {
  kMcbClearUi,
  kMcbRedraw,
  kMcbCommit,
  kMcbBeep,
  kMcbLookUp,
  kMcbUsageNotSaved,
};

// The fields that a kind does not use are empty.
struct McbEffect {
  McbEffectKind kind;
  McbUtf8Slice text;  // The committed text or the phrase to look up.
  size_t service;
};

// Receives what has to happen outside of the session, in order.
struct McbEffectReceiver {
  void (*receive)(void* context, McbEffect effect);
  void* context;
};

enum McbSelectionStyle {
  kMcbSelectStandard,
  kMcbSelectWithShiftDigits,
  kMcbSelectWithShiftReturn,
};

struct McbView {
  McbUtf8Slice text;
  int32_t cursor;  // In bytes, as are the ends of the marking.
  McbUtf8Slice tooltip;
  McbUtf8Slice hint;
  int32_t markStart;  // Both -1 when nothing is marked.
  int32_t markEnd;
  int32_t highlight;  // -1 when there are no candidates.
  McbSelectionStyle selectionStyle;
  bool forceVertical;
};

struct McbViewReceiver {
  void (*receive)(void* context, McbView view);
  void* context;
};

// One input session: the composition, the settings and what is on screen. The
// calls that take the language data may edit the user's phrases.
void* mcb_session_new();
void mcb_session_free(void* session);
void mcb_session_configure(void* session, void* data,
                           McbSettings settings, McbEffectReceiver receiver);
void mcb_session_set_messages(void* session, McbMessages messages);
// The names of the dictionaries a phrase can be looked up in.
void mcb_session_set_services(void* session, const McbUtf8Slice* names,
                              size_t count);
// An empty path keeps the usage counts in memory only.
void mcb_session_set_usage_path(void* session, McbUtf8Slice path);
// Returns whether the key was consumed.
bool mcb_session_press(void* session, void* data, McbKey key,
                       McbEffectReceiver receiver);
void mcb_session_select(void* session, void* data, size_t index,
                        McbEffectReceiver receiver);
void mcb_session_reset(void* session, void* data,
                       McbEffectReceiver receiver);
// candidates receives one call for each candidate.
void mcb_session_view(const void* session, McbViewReceiver receiver,
                      McbTextReceiver candidates);

// Which client the one composing state belongs to, and the texts finished for
// the other clients.
void* mcb_composition_owner_new();
void mcb_composition_owner_free(void* owner);
bool mcb_composition_owner_is(const void* owner, uint64_t client);
// Keeps finished, if not empty, for the previous owner.
void mcb_composition_owner_hand_over(void* owner, uint64_t client,
                                     McbUtf8Slice finished);
// Removes the oldest text kept for the client and passes it, or an empty one.
void mcb_composition_owner_take_text(void* owner, uint64_t client,
                                     McbTextReceiver receiver);

}  // extern "C"

namespace McBopomofo {

inline McbUtf8Slice ToSlice(const std::string& text) {
  return {text.data(), text.size()};
}

inline std::string ToString(McbUtf8Slice text) {
  return {text.data, text.length};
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

using SettingsFileHandle = std::unique_ptr<void, void (*)(void*)>;

inline SettingsFileHandle OpenSettingsFile(const std::string& userDirectory) {
  return {mcb_settings_file_new(ToSlice(userDirectory)),
          &mcb_settings_file_free};
}

using LanguageDataHandle = std::shared_ptr<void>;

inline LanguageDataHandle OpenLanguageData(const std::string& dataDirectory,
                                           const std::string& userDirectory) {
  return {
      mcb_language_data_new(ToSlice(dataDirectory), ToSlice(userDirectory)),
      &mcb_language_data_free};
}

}  // namespace McBopomofo

#endif  // SRC_RUSTCORE_H_
