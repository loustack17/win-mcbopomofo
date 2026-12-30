// Copyright (c) 2026 and onwards The McBopomofo Authors.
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

#pragma once
#include <SimpleConverter.hpp>
#include <filesystem>
#include <functional>
#include <memory>
#include <string>
#include <utility>

#include "DictionaryService.h"
#include "InputMode.h"
#include "Key.h"
#include "KeyboardLayout.h"
#include "RustCore.h"
#include "UIInterface.h"

namespace McBopomofo {

class McBopomofoLM;
class UserPhraseAdder;
class VariantAnnotator;

// Connects the input session, which is written in Rust, to the dictionaries,
// the user's phrases and the UI.
class InputController {
 public:
  // Templates in which %s and %d stand for what is filled in.
  struct LocalizedStrings {
    std::string cursorBetweenSyllables;
    std::string syllablesRequired;
    std::string syllablesMaximum;
    std::string phraseAlreadyExists;
    std::string pressEnterToAddThePhrase;
    std::string markingNotAvailable;
    std::string fontAnnotationTooltip;
    std::string fontAnnotationTooltipAdvanced;
    std::string boost;
    std::string exclude;
    std::string cancel;
    std::string boostPrompt;
    std::string excludePrompt;
  };

  InputController(std::shared_ptr<McBopomofoLM> languageModel,
                  std::shared_ptr<VariantAnnotator> variantAnnotator,
                  std::shared_ptr<UserPhraseAdder> userPhraseAdder,
                  UIInterface* ui, const LocalizedStrings& strings);
  ~InputController() = default;

  // Handles a key press and returns true if the key was consumed by the IME.
  bool handleKey(const Key& key);

  // Forces the current composing string to be committed and resets the state.
  void reset();

  // Selects a candidate by its index in the current candidate list.
  void selectCandidate(int index);

  // Settings passthrough
  void setInputMode(InputMode mode);
  void setKeyboardLayout(KeyboardLayout layout);
  void setSelectPhraseAfterCursorAsCandidate(bool flag);
  void setMoveCursorAfterSelection(bool flag);
  void setPutLowercaseLettersToComposingBuffer(bool flag);
  void setEscKeyClearsEntireComposingBuffer(bool flag);
  void setShiftEnterEnabled(bool flag);
  void setCtrlEnterKeyBehavior(KeyHandlerCtrlEnter behavior);
  void setAssociatedPhrasesEnabled(bool enabled);
  void setHalfWidthPunctuationEnabled(bool enabled);
  void setBopomofoFontAnnotationSupportEnabled(bool enabled);
  void setRepeatedPunctuationToSelectCandidateEnabled(bool enabled);
  void setCandidateUsageOrderEnabled(bool enabled);
  void setChooseCandidateUsingSpace(bool enabled);
  void setCandidateKeys(const std::string& keys);
  void setCandidateKeysCount(int count);
  void setCandidateWindowVertical(bool vertical);
  void setSelectionAction(const std::string& action);
  void setChineseConversionEnabled(bool enabled);
  void setCandidateFontSize(int size) { candidateFontSize_ = size; }
  void setCandidateWindowColors(
      const IPC::CandidateWindowColors& candidateWindowColors);
  void setBeepOnError(bool enabled) { beepOnError_ = enabled; }
  void refreshUI();

  // The file that counts chosen candidates.
  void setCandidateUsagePath(const std::filesystem::path& path);
  void loadDictionaryServices(const std::string& jsonPath);
  void setDataDirectory(const std::filesystem::path& dataDir);
  void toggleChineseConversion();

  // The highlighted candidate, or -1 when there are no candidates.
  int candidateIndex() const;

 private:
  struct SessionDeleter {
    void operator()(void* session) const { mcb_session_free(session); }
  };

  // A copy of McbEffect that outlives the call into the session.
  struct Effect {
    McbEffectKind kind;
    std::string reading;
    std::string text;
    size_t service;
  };

  // The sets of candidate keys that can be chosen.
  static constexpr const char* kDigitKeys = "123456789";
  static constexpr const char* kHomeRowKeys = "asdfghjkl";
  static constexpr const char* kBottomRowKeys = "asdfzxcvb";
  static constexpr int kFewestKeys = 4;
  static constexpr int kMostKeys = 9;

  template <typename T>
  void change_(T& setting, T value) {
    setting = std::move(value);
    applySettings_();
  }
  void applySettings_();
  McbSources sources_() const;
  void offerChineseConversion_();
  // Performs what a call into the session asks for, after it has returned.
  void deliver_(const std::function<void(McbEffectReceiver)>& call);
  void perform_(const Effect& effect);
  IPC::StateUpdatePayload buildStateUpdatePayload_() const;

  std::shared_ptr<McBopomofoLM> lm_;
  std::shared_ptr<VariantAnnotator> variantAnnotator_;
  std::shared_ptr<UserPhraseAdder> userPhraseAdder_;
  UIInterface* ui_;
  std::unique_ptr<void, SessionDeleter> session_;
  DictionaryServices dictionaryServices_;

  McbSettings settings_{};
  std::string candidateKeys_ = kDigitKeys;
  int candidateKeysCount_ = kMostKeys;
  int candidateFontSize_ = 16;
  IPC::CandidateWindowColors candidateWindowColors_;
  bool beepOnError_ = true;
  bool chineseConversionEnabled_ = false;

  std::unique_ptr<opencc::SimpleConverter> openccConverter_;
};

}  // namespace McBopomofo
