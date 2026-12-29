// Copyright (c) 2022 and onwards The McBopomofo Authors.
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

#include "KeyHandler.h"

#include <algorithm>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "LanguageModelLoader.h"
#include "RustCore.h"
#include "UTFHelper.h"

namespace McBopomofo {

constexpr char kPunctuationListKey = '`';  // Hit the key to bring up the list.
constexpr char kPunctuationListUnigramKey[] = "_punctuation_list";
constexpr char kPunctuationKeyPrefix[] = "_punctuation_";
constexpr char kCtrlPunctuationKeyPrefix[] = "_ctrl_punctuation_";
constexpr char kHalfWidthPunctuationKeyPrefix[] = "_half_punctuation_";
constexpr char kLetterPrefix[] = "_letter_";
constexpr char kNumPadPrefix[] = "_numpad_";

static std::unique_ptr<InputState> BuildInputModeState(
    McbInputMode mode, const std::string& typed,
    std::vector<std::string> candidates) {
  switch (mode) {
    case kMcbBig5Input:
      return std::make_unique<InputStates::Big5>(typed);
    case kMcbNumberInput:
      return std::make_unique<InputStates::NumberInput>(typed,
                                                        std::move(candidates));
    case kMcbIcuTransformInput:
      return std::make_unique<InputStates::IcuTransformInput>(
          typed, std::move(candidates));
  }
  return std::make_unique<InputStates::EmptyIgnoringPrevious>();
}

// Returns false when the key is left to the shown candidates.
static bool PressInInputMode(McbInputMode mode, const void* dictionary,
                             const std::string& typed, size_t shownCandidates,
                             Key key,
                             const KeyHandler::StateCallback& stateCallback,
                             const KeyHandler::ErrorCallback& errorCallback) {
  std::string text;
  std::vector<std::string> candidates;
  switch (mcb_input_mode_press(mode, dictionary, ToSlice(typed),
                               shownCandidates, key.ascii, AppendTo(text),
                               AppendTo(candidates))) {
    case kMcbModeNotHandled:
      return false;
    case kMcbModeRefused:
      errorCallback();
      break;
    case kMcbModeChanged:
      stateCallback(BuildInputModeState(mode, text, std::move(candidates)));
      break;
    case kMcbModeCommitted:
      stateCallback(std::make_unique<InputStates::Committing>(text));
      break;
    case kMcbModeFailed:
      errorCallback();
      stateCallback(std::make_unique<InputStates::Empty>());
      break;
    case kMcbModeLeft:
      stateCallback(std::make_unique<InputStates::EmptyIgnoringPrevious>());
      break;
  }
  return true;
}

static std::optional<McbOutputForm> OutputFormOf(KeyHandlerCtrlEnter behavior) {
  switch (behavior) {
    case KeyHandlerCtrlEnter::OutputBpmfReadings:
      return kMcbOutputReadings;
    case KeyHandlerCtrlEnter::OutputHTMLRubyText:
      return kMcbOutputHtmlRuby;
    case KeyHandlerCtrlEnter::OutputHanyuPinyin:
      return kMcbOutputHanyuPinyin;
    case KeyHandlerCtrlEnter::OutputTaiwanBrailleUnicode:
      return kMcbOutputBrailleUnicode;
    case KeyHandlerCtrlEnter::OutputTaiwanBrailleAscii:
      return kMcbOutputBrailleAscii;
    case KeyHandlerCtrlEnter::Disabled:
      break;
  }
  return std::nullopt;
}

KeyHandler::KeyHandler(
    std::shared_ptr<McBopomofoLM> languageModel,
    std::shared_ptr<VariantAnnotator> variantAnnotator,
    std::shared_ptr<UserPhraseAdder> userPhraseAdder,
    std::unique_ptr<LocalizedStrings> localizedStrings)
    : lm_(std::move(languageModel)),
      userPhraseAdder_(std::move(userPhraseAdder)),
      localizedStrings_(std::move(localizedStrings)),
      composition_(lm_, std::move(variantAnnotator)) {}

bool KeyHandler::handle(Key key, McBopomofo::InputState* state,
                        StateCallback stateCallback,
                        ErrorCallback errorCallback) {
  if (key.ascii == '\\' && key.ctrlPressed) {
    auto seq = std::make_unique<InputStates::StateSequence>();
    seq->push_back(std::make_unique<InputStates::Empty>());
    seq->push_back(std::make_unique<InputStates::SelectingFeature>(
        [this](std::string input) { return lm_->convertMacro(input); }));
    stateCallback(std::move(seq));
    reset();
    return true;
  }

  auto* big5 = dynamic_cast<InputStates::Big5*>(state);
  if (big5 != nullptr) {
    return handleBig5(key, big5, stateCallback, errorCallback);
  }

  // From Key's definition, if shiftPressed is true, it can't be a simple key
  // that can be represented by ASCII.
  char simpleAscii =
      (key.ctrlPressed || key.shiftPressed || key.isFromNumberPad) ? '\0'
                                                                   : key.ascii;
  const bool uppercaseLetter = simpleAscii >= 'A' && simpleAscii <= 'Z';

  // See if it's valid BPMF reading.
  bool keyConsumedByReading = false;
  if (!uppercaseLetter && composition_.acceptsKey(simpleAscii)) {
    composition_.pushKey(simpleAscii);
    keyConsumedByReading = true;
    // If asciiChar does not lead to a tone marker, we are done. Tone marker
    // would lead to composing of the reading, which is handled after this.
    if (!composition_.readingState().hasTone) {
      stateCallback(buildInputtingState());
      return true;
    }
  }

  // Compose the reading if either there's a tone marker, or if the reading is
  // not empty, and space is pressed.
  const McbReadingState reading = composition_.readingState();
  bool shouldComposeReading =
      (reading.hasTone && !reading.hasToneOnly) ||
      (!reading.isEmpty && simpleAscii == Key::SPACE);

  if (shouldComposeReading) {
    if (!composition_.composeReading(
            inputMode_ != McBopomofo::InputMode::PlainBopomofo)) {
      errorCallback();
      stateCallback(buildStateWithoutReading());
      return true;
    }
    if (inputMode_ == McBopomofo::InputMode::McBopomofo &&
        associatedPhrasesEnabled_) {
      auto inputting = buildInputtingState();
      auto copy = std::make_unique<InputStates::Inputting>(*inputting);
      stateCallback(std::move(inputting));
      handleAssociatedPhrases(copy.get(), stateCallback, errorCallback, true);
    } else if (inputMode_ == McBopomofo::InputMode::PlainBopomofo) {
      auto inputting = buildInputtingState();
      auto choosingCandidate =
          buildChoosingCandidateState(inputting.get(), composition_.cursor());
      if (choosingCandidate->candidates.size() == 1) {
        reset();
        std::string reading = choosingCandidate->candidates[0].reading;
        std::string value = choosingCandidate->candidates[0].value;
        auto committingState = std::make_unique<InputStates::Committing>(value);
        stateCallback(std::move(committingState));

        if (associatedPhrasesEnabled_) {
          auto associatedPhrasesPlainState =
              buildAssociatedPhrasesPlainState(reading, value);
          if (associatedPhrasesPlainState != nullptr) {
            stateCallback(std::move(associatedPhrasesPlainState));
          }
        }
      } else {
        stateCallback(std::move(choosingCandidate));
      }
    } else {
      auto inputting = buildInputtingState();
      stateCallback(std::move(inputting));
    }
    return true;
  }

  // The only possibility for this to be true is that the Bopomofo reading
  // already has a tone marker but the last key is *not* a tone marker key. An
  // example is the sequence "6u" with the Standard layout, which produces "ㄧˊ"
  // but does not compose. Only sequences such as "u6", "6u6", "6u3", or "6u "
  // would compose.
  if (keyConsumedByReading) {
    stateCallback(buildInputtingState());
    return true;
  }

  auto* maybeNotEmptyState = dynamic_cast<InputStates::NotEmpty*>(state);

  // Shift + Space: emit a space directly.
  // Space also emits a space if not configured as a candidate choosing key.
  if (maybeNotEmptyState != nullptr && key.ascii == Key::SPACE &&
      (key.shiftPressed || !chooseCandidateUsingSpace_)) {
    composition_.insert(" ");
    auto inputtingState = buildInputtingState();
    if (composition_.cursor() >= composition_.length()) {
      // Steal the composingBuffer built by the inputting state.
      auto committingState = std::make_unique<InputStates::Committing>(
          inputtingState->composingBuffer);
      stateCallback(std::move(committingState));
      reset();
    } else {
      stateCallback(std::move(inputtingState));
    }
    return true;
  }

  // Space hit: see if we should enter the candidate choosing state.
  if ((simpleAscii == Key::SPACE || key.name == Key::KeyName::DOWN) &&
      maybeNotEmptyState != nullptr && composition_.readingState().isEmpty) {
    size_t originalCursor = composition_.cursor();
    if (originalCursor == composition_.length() && moveCursorAfterSelection_) {
      composition_.stepBackToCandidates();
    }
    auto candidateState = buildChoosingCandidateState(
        buildInputtingState().get(), originalCursor);
    stateCallback(std::move(candidateState));
    return true;
  }

  // Esc hit.
  if (simpleAscii == Key::ESC) {
    if (maybeNotEmptyState == nullptr) {
      return false;
    }

    if (escKeyClearsEntireComposingBuffer_) {
      reset();
      stateCallback(std::make_unique<InputStates::EmptyIgnoringPrevious>());
      return true;
    }

    if (!composition_.readingState().isEmpty) {
      composition_.clearReading();
      stateCallback(buildStateWithoutReading());
    } else {
      stateCallback(buildInputtingState());
    }
    return true;
  }

  // Tab key.
  if (key.ascii == Key::TAB) {
    return handleTabKey(key.shiftPressed, state, stateCallback, errorCallback);
  }

  // Cursor keys.
  if (key.isCursorKeys()) {
    return handleCursorKeys(key, state, stateCallback, errorCallback);
  }

  // Backspace and Del.
  if (key.isDeleteKeys()) {
    return handleDeleteKeys(key, state, stateCallback, errorCallback);
  }

  // Question key
  if (key.ascii == '?') {
    auto* marking = dynamic_cast<InputStates::Marking*>(state);
    if (marking != nullptr) {
      // Enter the state to select a dictionary service.
      std::string markedText = marking->markedText;
      auto copy = std::make_unique<InputStates::Marking>(*marking);
      auto selecting =
          buildSelectingDictionaryState(std::move(copy), markedText, 0);
      stateCallback(std::move(selecting));
      return true;
    }
  }

  // Enter.
  if (key.ascii == Key::RETURN) {
    if (maybeNotEmptyState == nullptr) {
      return false;
    }

    if (!composition_.readingState().isEmpty) {
      errorCallback();
      stateCallback(buildInputtingState());
      return true;
    }

    // Shift + Enter
    if (shiftEnterEnabled_ && key.shiftPressed &&
        inputMode_ == InputMode::McBopomofo) {
      handleAssociatedPhrases(dynamic_cast<InputStates::Inputting*>(state),
                              stateCallback, errorCallback, false);
      return true;
    }

    // Ctrl + Enter
    if (key.ctrlPressed && inputMode_ == InputMode::McBopomofo) {
      const std::optional<McbOutputForm> form = OutputFormOf(ctrlEnterKey_);
      if (!form) {
        return false;
      }
      stateCallback(std::make_unique<InputStates::Committing>(
          composition_.output(*form)));
      reset();
      return true;
    }

    // See if we are in Marking state, and, if a valid mark, accept it.
    if (auto* marking = dynamic_cast<InputStates::Marking*>(state)) {
      if (marking->acceptable) {
        userPhraseAdder_->addUserPhrase(marking->reading, marking->markedText);
        onAddNewPhrase_(marking->markedText);

        // If the cursor was at the end of the buffer when the marking started,
        // move back.
        if (marking->markStartGridCursorIndex == composition_.length() &&
            composition_.cursor() < marking->markStartGridCursorIndex) {
          composition_.setCursor(composition_.length());
        }

        stateCallback(buildInputtingState());
      } else {
        errorCallback();
        stateCallback(buildMarkingState(marking->markStartGridCursorIndex));
      }
      return true;
    }

    auto inputtingState = buildInputtingState();
    // Steal the composingBuffer built by the inputting state.
    auto committingState = std::make_unique<InputStates::Committing>(
        inputtingState->composingBuffer);
    stateCallback(std::move(committingState));
    reset();
    return true;
  }

  // Question key
  if (simpleAscii == '?') {
    auto* marking = dynamic_cast<InputStates::Marking*>(state);
    if (marking != nullptr) {
      // Enter the state to select a dictionary service.
      std::string markedText = marking->markedText;
      auto copy = std::make_unique<InputStates::Marking>(*marking);
      auto selecting =
          buildSelectingDictionaryState(std::move(copy), markedText, 0);
      stateCallback(std::move(selecting));
      return true;
    }
  }

  // Punctuation key: backtick or grave accent.
  if (simpleAscii == kPunctuationListKey &&
      lm_->hasUnigrams(kPunctuationListUnigramKey)) {
    if (composition_.readingState().isEmpty) {
      composition_.insert(kPunctuationListUnigramKey);

      size_t originalCursor = composition_.cursor();
      composition_.stepBackToCandidates();
      auto inputtingState = buildInputtingState();
      auto choosingCandidateState =
          buildChoosingCandidateState(inputtingState.get(), originalCursor);
      auto choosingPunctuationList =
          std::make_unique<InputStates::ChoosingPunctuationList>(
              *choosingCandidateState);
      stateCallback(std::move(choosingPunctuationList));
    } else {
      // Punctuation ignored if a bopomofo reading is active..
      errorCallback();
    }
    return true;
  }

  if (key.ascii != 0 && !key.isFromNumberPad) {
    std::string chrStr(1, key.ascii);
    std::string unigram;

    if (key.ctrlPressed) {
      unigram = std::string(kCtrlPunctuationKeyPrefix) + chrStr;
      return handlePunctuation(unigram, state, stateCallback, errorCallback);
    }

    if (halfWidthPunctuationEnabled_) {
      auto canPassThrough = [&](const std::string& punctuationKey) {
        if (inputMode_ != InputMode::McBopomofo ||
            repeatedPunctuationToSelectCandidateEnabled_ ||
            dynamic_cast<InputStates::Empty*>(state) == nullptr ||
            !composition_.isEmpty()) {
          return false;
        }
        auto unigrams = lm_->getUnigrams(punctuationKey);
        auto selected = std::max_element(
            unigrams.begin(), unigrams.end(),
            [](const auto& lhs, const auto& rhs) {
              return lhs.score < rhs.score;
            });
        return selected != unigrams.end() && selected->value == chrStr;
      };
      unigram = std::string(kHalfWidthPunctuationKeyPrefix) +
                KeyboardLayoutName(composition_.keyboardLayout()) + "_" + chrStr;
      if (canPassThrough(unigram)) {
        return false;
      }
      if (handlePunctuation(unigram, state, stateCallback, errorCallback)) {
        return true;
      }

      unigram = std::string(kHalfWidthPunctuationKeyPrefix) + chrStr;
      if (canPassThrough(unigram)) {
        return false;
      }
      if (handlePunctuation(unigram, state, stateCallback, errorCallback)) {
        return true;
      }
    }

    // Bopomofo layout-specific punctuation handling.
    unigram = std::string(kPunctuationKeyPrefix) +
              KeyboardLayoutName(composition_.keyboardLayout()) + "_" + chrStr;
    if (handlePunctuation(unigram, state, stateCallback, errorCallback)) {
      return true;
    }

    // Not handled, try generic punctuations.
    unigram = std::string(kPunctuationKeyPrefix) + chrStr;
    if (handlePunctuation(unigram, state, stateCallback, errorCallback)) {
      return true;
    }

    if (simpleAscii >= '0' && simpleAscii <= '9' &&
        composition_.readingState().isEmpty) {
      if (composition_.cursor() == composition_.length()) {
        auto committing = std::make_unique<InputStates::Committing>(
            buildInputtingState()->composingBuffer + chrStr);
        reset();
        stateCallback(std::move(committing));
      } else {
        composition_.insert(chrStr);
        stateCallback(buildInputtingState());
      }
      return true;
    }

    // Upper case letters.
    if (uppercaseLetter) {
      unigram = std::string(kLetterPrefix) + chrStr;
      if (putLowercaseLettersToComposingBuffer_) {
        // Ignore return value, since we always return true below.
        handlePunctuation(unigram, state, stateCallback, errorCallback);
      } else {
        // If current state is *not* NonEmpty, it must be Empty.
        if (maybeNotEmptyState == nullptr) {
          stateCallback(std::make_unique<InputStates::Committing>(chrStr));
          reset();
          return true;
        }

        // Choose the uppercase letter.
        composition_.insertWithValue(unigram, chrStr);
        auto inputtingState = buildInputtingState();
        // Steal the composingBuffer built by the inputting state.
        auto committingState = std::make_unique<InputStates::Committing>(
            inputtingState->composingBuffer);
        stateCallback(std::move(committingState));
        reset();
      }
      return true;
    }
  }

  if (key.ascii != 0 && key.isFromNumberPad && maybeNotEmptyState != nullptr) {
    std::string unigram = kNumPadPrefix + std::string(1, key.ascii);
    composition_.insert(unigram);
    stateCallback(buildInputtingState());
    return true;
  }

  // No key is handled. Refresh and consume the key.
  if (composition_.isEmpty()) {
    return false;
  }

  if (maybeNotEmptyState != nullptr) {
    // It is possible that FCITX just passes a single shift key event here.
    // When it is in the marking state, we do not want to go back to the
    // inputting state anyway.
    auto* marking = dynamic_cast<InputStates::Marking*>(state);
    if (marking != nullptr) {
      return true;
    }
    errorCallback();
    stateCallback(buildInputtingState());
    return true;
  }

  return false;
}

void KeyHandler::candidateSelected(
    const InputStates::ChoosingCandidate::Candidate& candidate,
    size_t originalCursor, StateCallback stateCallback) {
  if (inputMode_ == InputMode::PlainBopomofo) {
    reset();
    std::string reading = candidate.reading;
    std::string value = candidate.value;
    std::unique_ptr<InputStates::Committing> committingState =
        std::make_unique<InputStates::Committing>(value);
    stateCallback(std::move(committingState));

    if (associatedPhrasesEnabled_) {
      auto associatedPhrasesPlainState =
          buildAssociatedPhrasesPlainState(reading, value);
      if (associatedPhrasesPlainState != nullptr) {
        stateCallback(std::move(associatedPhrasesPlainState));
      }
    }
    return;
  }

  composition_.choose(candidate, originalCursor, moveCursorAfterSelection_);
  if (candidateUsageOrderEnabled_) {
    composition_.recordSelection(candidate);
  }
  auto inputting = buildInputtingState();
  auto copy = std::make_unique<InputStates::Inputting>(*inputting);
  stateCallback(std::move(inputting));

  if (associatedPhrasesEnabled_) {
    handleAssociatedPhrases(
        dynamic_cast<InputStates::Inputting*>(copy.get()), stateCallback,
        []() {}, true);
  }
}
void KeyHandler::candidateAssociatedPhraseSelected(
    size_t cursorIndex,
    const InputStates::ChoosingCandidate::Candidate& candidate,
    const std::string& selectedReading, const std::string& selectedValue,
    const StateCallback& stateCallback) {
  composition_.insertCompletion(cursorIndex, selectedReading, selectedValue,
                                candidate);
  stateCallback(buildInputtingState());
}

bool KeyHandler::hasDictionaryServices() {
  return dictionaryServices_.hasServices();
}

void KeyHandler::dictionaryServiceSelected(std::string phrase, size_t index,
                                           InputState* currentState,
                                           StateCallback stateCallback) {
  dictionaryServices_.lookup(phrase, index, currentState, stateCallback);
  if (auto* selDict =
          dynamic_cast<InputStates::SelectingDictionary*>(currentState)) {
    stateCallback(std::move(selDict->previousState));
  }
}

bool KeyHandler::candidatePanelPunctuationMaybeEntered(
    Key key, size_t originalCursor, StateCallback stateCallback) {
  if (key.ascii == 0) {
    return false;
  }

  if (key.ascii == '`') {
    auto newState = std::make_unique<InputStates::SelectingFeature>(
        [this](std::string input) { return lm_->convertMacro(input); });
    stateCallback(std::move(newState));
    return true;
  }

  std::string unigramKey =
      std::string(kPunctuationListUnigramKey) + "_" + key.ascii;
  if (!lm_->hasUnigrams(unigramKey)) {
    return false;
  }

  composition_.deleteCandidateReading();
  composition_.insert(unigramKey);

  if (inputMode_ == InputMode::PlainBopomofo) {
    auto inputtingState = buildInputtingState();
    auto choosingCandidates =
        buildChoosingCandidateState(inputtingState.get(), originalCursor);
    if (choosingCandidates->candidates.size() == 1) {
      reset();
      std::string text = choosingCandidates->candidates[0].value;
      auto committing = std::make_unique<InputStates::Committing>(text);
      stateCallback(std::move(committing));
    } else {
      stateCallback(std::move(choosingCandidates));
    }
  } else {
    stateCallback(buildInputtingState());
  }
  return true;
}

void KeyHandler::candidatePanelPunctuationListCancelled(
    size_t originalCursor, StateCallback stateCallback) {
  if (inputMode_ == InputMode::PlainBopomofo) {
    reset();
    std::unique_ptr<InputStates::EmptyIgnoringPrevious>
        emptyIgnorePreviousState =
            std::make_unique<InputStates::EmptyIgnoringPrevious>();
    stateCallback(std::move(emptyIgnorePreviousState));
    return;
  }
  composition_.deleteCandidateReading();
  composition_.setCursor(originalCursor > 0 ? originalCursor - 1 : 0);
  if (composition_.length() == 0) {
    reset();
    stateCallback(std::make_unique<InputStates::EmptyIgnoringPrevious>());
  } else {
    stateCallback(buildInputtingState());
  }
}

void KeyHandler::candidatePanelCancelled(size_t originalCursor,
                                         StateCallback stateCallback) {
  if (inputMode_ == InputMode::PlainBopomofo) {
    reset();
    std::unique_ptr<InputStates::EmptyIgnoringPrevious>
        emptyIgnorePreviousState =
            std::make_unique<InputStates::EmptyIgnoringPrevious>();
    stateCallback(std::move(emptyIgnorePreviousState));
    return;
  }
  composition_.setCursor(originalCursor);
  if (composition_.isEmpty()) {
    stateCallback(std::make_unique<InputStates::EmptyIgnoringPrevious>());
  } else {
    stateCallback(buildInputtingState());
  }
}

bool KeyHandler::handleCandidateKeyForTraditionalBopomofoIfRequired(
    Key key, SelectCurrentCandidateCallback SelectCurrentCandidateCallback,
    StateCallback stateCallback, ErrorCallback errorCallback) {
  if (inputMode_ != McBopomofo::InputMode::PlainBopomofo) {
    return false;
  }

  const char chrStr = key.ascii;

  std::string customPunctuation =
      std::string(kPunctuationKeyPrefix) +
      KeyboardLayoutName(composition_.keyboardLayout()) + "_" +
      std::string(1, key.ascii);

  std::string punctuation = kPunctuationKeyPrefix + std::string(1, key.ascii);
  bool shouldAutoSelectCandidate = composition_.acceptsKey(chrStr) ||
                                   lm_->hasUnigrams(customPunctuation) ||
                                   lm_->hasUnigrams(punctuation);
  if (!shouldAutoSelectCandidate) {
    if (chrStr >= 'A' && chrStr <= 'Z') {
      std::string letter = std::string(kLetterPrefix) + chrStr;
      if (lm_->hasUnigrams(letter)) {
        shouldAutoSelectCandidate = true;
      }
    }
  }

  if (shouldAutoSelectCandidate) {
    SelectCurrentCandidateCallback();
    reset();
    handle(key, std::make_unique<InputStates::Empty>().get(), stateCallback,
           errorCallback);
    return true;
  }
  return false;
}

void KeyHandler::boostPhrase(const std::string& reading,
                             const std::string& value) {
  userPhraseAdder_->addUserPhrase(reading, value);
  onAddNewPhrase_(value);
}

void KeyHandler::excludePhrase(const std::string& reading,
                               const std::string& value) {
  userPhraseAdder_->removeUserPhrase(reading, value);
  onAddNewPhrase_(value);
}

void KeyHandler::reset() { composition_.clear(); }

#pragma region Settings

McBopomofo::InputMode KeyHandler::inputMode() { return inputMode_; }

void KeyHandler::setInputMode(McBopomofo::InputMode mode) { inputMode_ = mode; }

std::unique_ptr<InputState> KeyHandler::setKeyboardLayout(
    KeyboardLayout layout) {
  const bool hadReading = !composition_.readingState().isEmpty;
  composition_.setKeyboardLayout(layout);
  const bool readingDiscarded =
      hadReading && composition_.readingState().isEmpty;
  return readingDiscarded ? buildStateWithoutReading() : nullptr;
}

void KeyHandler::setSelectPhraseAfterCursorAsCandidate(bool flag) {
  composition_.setSelectsAfterCursor(flag);
}

void KeyHandler::setMoveCursorAfterSelection(bool flag) {
  moveCursorAfterSelection_ = flag;
}

void KeyHandler::setPutLowercaseLettersToComposingBuffer(bool flag) {
  putLowercaseLettersToComposingBuffer_ = flag;
}

void KeyHandler::setEscKeyClearsEntireComposingBuffer(bool flag) {
  escKeyClearsEntireComposingBuffer_ = flag;
}

void KeyHandler::setShiftEnterEnabled(bool flag) { shiftEnterEnabled_ = flag; }

void KeyHandler::setCtrlEnterKeyBehavior(KeyHandlerCtrlEnter behavior) {
  ctrlEnterKey_ = behavior;
}

void KeyHandler::setAssociatedPhrasesEnabled(bool enabled) {
  associatedPhrasesEnabled_ = enabled;
}

void KeyHandler::setHalfWidthPunctuationEnabled(bool enabled) {
  halfWidthPunctuationEnabled_ = enabled;
}

void KeyHandler::setOnAddNewPhrase(
    std::function<void(const std::string&)> onAddNewPhrase) {
  onAddNewPhrase_ = std::move(onAddNewPhrase);
}

void KeyHandler::setCandidateUsageOrderEnabled(bool enabled) {
  candidateUsageOrderEnabled_ = enabled;
}

void KeyHandler::setCandidateUsagePath(const std::filesystem::path& path) {
  composition_.setUsagePath(path);
}

void KeyHandler::setRepeatedPunctuationToSelectCandidateEnabled(bool enabled) {
  repeatedPunctuationToSelectCandidateEnabled_ = enabled;
}

void KeyHandler::setChooseCandidateUsingSpace(bool enabled) {
  chooseCandidateUsingSpace_ = enabled;
}

void KeyHandler::setBopomofoFontAnnotationSupportEnabled(bool enabled) {
  bopomofoFontAnnotationSupportEnabled_ = enabled;
  composition_.setFontAnnotationEnabled(enabled);
}

void KeyHandler::setChineseConversionEnabled(bool enabled) {
  chineseConversionEnabled_ = enabled;
  lm_->setExternalConverterEnabled(enabled);
}

#pragma endregion Settings

#pragma region Key_Handling

bool KeyHandler::handleAssociatedPhrases(InputStates::Inputting* state,
                                         StateCallback stateCallback,
                                         ErrorCallback errorCallback,
                                         bool autoTriggered) {
  const size_t cursor = composition_.cursor();

  // We need to find the word *before* the cursor, so cursor must be >= 1.
  if (cursor < 1) {
    errorCallback();
    return true;
  }
  if (state != nullptr) {
    Composition::Prefix prefix;
    switch (composition_.findPrefixBeforeCursor(prefix)) {
      case kMcbNoWordBeforeCursor:
        errorCallback();
        return true;
      case kMcbPrefixFound:
        stateCallback(buildAssociatedPhrasesState(
            buildInputtingState(), prefix.position, prefix.reading,
            prefix.value, /*selectedCandidateIndex=*/0, autoTriggered));
        return true;
      case kMcbNothingContinues:
        break;
    }
  }

  if (!autoTriggered) {
    errorCallback();
  }

  return true;
}

bool KeyHandler::handleTabKey(bool isShiftPressed,
                              McBopomofo::InputState* state,
                              const StateCallback& stateCallback,
                              const ErrorCallback& errorCallback) {
  if (composition_.isEmpty()) {
    return false;
  }

  if (dynamic_cast<InputStates::Inputting*>(state) == nullptr ||
      !composition_.readingState().isEmpty ||
      !composition_.cycleCandidate(isShiftPressed, ordersCandidatesByUsage())) {
    errorCallback();
    return true;
  }

  stateCallback(buildInputtingState());
  return true;
}

bool KeyHandler::handleCursorKeys(Key key, McBopomofo::InputState* state,
                                  const StateCallback& stateCallback,
                                  const ErrorCallback& errorCallback) {
  if (dynamic_cast<InputStates::Inputting*>(state) == nullptr &&
      dynamic_cast<InputStates::Marking*>(state) == nullptr) {
    return false;
  }
  size_t markBeginCursorIndex = composition_.cursor();
  auto* marking = dynamic_cast<InputStates::Marking*>(state);
  if (marking != nullptr) {
    markBeginCursorIndex = marking->markStartGridCursorIndex;
  }

  if (!composition_.readingState().isEmpty) {
    errorCallback();
    stateCallback(buildInputtingState());
    return true;
  }

  bool isValidMove = false;
  switch (key.name) {
    case Key::KeyName::LEFT:
      isValidMove = composition_.moveCursor(kMcbCursorLeft);
      break;
    case Key::KeyName::RIGHT:
      isValidMove = composition_.moveCursor(kMcbCursorRight);
      break;
    case Key::KeyName::HOME:
      isValidMove = composition_.moveCursor(kMcbCursorHome);
      break;
    case Key::KeyName::END:
      isValidMove = composition_.moveCursor(kMcbCursorEnd);
      break;
    default:
      // Ignored.
      break;
  }

  if (!isValidMove) {
    errorCallback();
  }

  if (key.shiftPressed && composition_.cursor() != markBeginCursorIndex) {
    stateCallback(buildMarkingState(markBeginCursorIndex));
  } else {
    stateCallback(buildInputtingState());
  }
  return true;
}

bool KeyHandler::handleDeleteKeys(Key key, McBopomofo::InputState* state,
                                  const StateCallback& stateCallback,
                                  const ErrorCallback& errorCallback) {
  if (dynamic_cast<InputStates::NotEmpty*>(state) == nullptr) {
    return false;
  }

  const McbReadingState reading = composition_.readingState();
  if (reading.hasToneOnly) {
    composition_.clearReading();
  } else if (reading.isEmpty) {
    bool isValidDelete = false;

    if (key.ascii == Key::BACKSPACE) {
      isValidDelete = composition_.deleteReading(kMcbDeleteBeforeCursor);
    } else if (key.ascii == Key::DELETE) {
      isValidDelete = composition_.deleteReading(kMcbDeleteAfterCursor);
    }
    if (!isValidDelete) {
      errorCallback();
      stateCallback(buildInputtingState());
      return true;
    }
  } else {
    if (key.ascii == Key::BACKSPACE) {
      composition_.backspaceReading();
    } else {
      // Del not supported when bopomofo reading is active.
      errorCallback();
    }
  }

  if (composition_.isEmpty()) {
    // Cancel the previous input state if everything is empty now.
    stateCallback(std::make_unique<InputStates::EmptyIgnoringPrevious>());
  } else {
    stateCallback(buildInputtingState());
  }
  return true;
}

bool KeyHandler::handlePunctuation(const std::string& punctuationUnigramKey,
                                   McBopomofo::InputState* state,
                                   const StateCallback& stateCallback,
                                   const ErrorCallback& errorCallback) {
  if (!lm_->hasUnigrams(punctuationUnigramKey)) {
    return false;
  }

  if (repeatedPunctuationToSelectCandidateEnabled_ &&
      composition_.hasAlternativesBeforeCursor(punctuationUnigramKey)) {
    const size_t cursor = composition_.cursor();
    composition_.stepBackToCandidates();
    handleTabKey(false, state, stateCallback, errorCallback);
    composition_.setCursor(cursor);
    stateCallback(buildInputtingState());
    return true;
  }

  if (!composition_.readingState().isEmpty) {
    errorCallback();
    stateCallback(buildInputtingState());
    return true;
  }

  composition_.insert(punctuationUnigramKey);

  if (inputMode_ == McBopomofo::InputMode::PlainBopomofo) {
    auto inputting = buildInputtingState();
    auto choosingCandidate =
        buildChoosingCandidateState(inputting.get(), composition_.cursor());
    if (choosingCandidate->candidates.size() == 1) {
      reset();
      std::string value = choosingCandidate->candidates[0].value;
      auto committingState = std::make_unique<InputStates::Committing>(value);
      stateCallback(std::move(committingState));
    } else {
      stateCallback(std::move(choosingCandidate));
    }
  } else {
    auto inputting = buildInputtingState();
    if (!repeatedPunctuationToSelectCandidateEnabled_ &&
        composition_.cursor() == composition_.length()) {
      auto committing = std::make_unique<InputStates::Committing>(
          inputting->composingBuffer);
      reset();
      stateCallback(std::move(committing));
      return true;
    }
    auto copy = std::make_unique<InputStates::Inputting>(*inputting);
    stateCallback(std::move(inputting));
    if (associatedPhrasesEnabled_) {
      handleAssociatedPhrases(copy.get(), stateCallback, errorCallback, true);
    }
  }

  return true;
}

bool KeyHandler::handleNumberInput(Key key,
                                   McBopomofo::InputStates::NumberInput* state,
                                   StateCallback stateCallback,
                                   KeyHandler::ErrorCallback errorCallback) {
  return PressInInputMode(kMcbNumberInput, lm_->dictionary(), state->number,
                          state->candidates.size(), key, stateCallback,
                          errorCallback);
}

bool KeyHandler::handleBig5(Key key, McBopomofo::InputStates::Big5* state,
                            StateCallback stateCallback,
                            KeyHandler::ErrorCallback errorCallback) {
  return PressInInputMode(kMcbBig5Input, lm_->dictionary(), state->hexCode, 0,
                          key, stateCallback, errorCallback);
}

bool KeyHandler::handleIcuTransformInput(
    Key key, McBopomofo::InputStates::IcuTransformInput* state,
    StateCallback stateCallback, KeyHandler::ErrorCallback errorCallback) {
  return PressInInputMode(kMcbIcuTransformInput, lm_->dictionary(),
                          state->string, state->candidates.size(), key,
                          stateCallback, errorCallback);
}

#pragma endregion Key_Handling

#pragma region Build_States

std::unique_ptr<InputStates::Inputting> KeyHandler::buildInputtingState() {
  const Composition::Text composed = composition_.text();

  std::string tooltip;
  if (composed.betweenReadings) {
    tooltip = localizedStrings_->cursorIsBetweenSyllables(
        composed.betweenReadings->first, composed.betweenReadings->second);
  }
  if (composed.annotation) {
    std::string annotationTooltip =
        localizedStrings_->bopomofoFontAnnotationModeTooltip(
            composed.annotation->hasVariantSelector,
            composed.annotation->hasPua);
    if (tooltip.empty()) {
      tooltip = annotationTooltip;
    } else {
      tooltip = tooltip + " / " + annotationTooltip;
    }
  }

  return std::make_unique<InputStates::Inputting>(composed.text,
                                                  composed.cursor, tooltip);
}

std::unique_ptr<InputState> KeyHandler::buildStateWithoutReading() {
  if (composition_.length() == 0) {
    return std::make_unique<InputStates::EmptyIgnoringPrevious>();
  }
  return buildInputtingState();
}

std::unique_ptr<InputStates::ChoosingCandidate>
KeyHandler::buildChoosingCandidateState(InputStates::NotEmpty* nonEmptyState,
                                        size_t originalCursor) {
  return std::make_unique<InputStates::ChoosingCandidate>(
      nonEmptyState->composingBuffer, nonEmptyState->cursorIndex,
      originalCursor, composition_.candidates(ordersCandidatesByUsage()));
}

std::unique_ptr<InputStates::Marking> KeyHandler::buildMarkingState(
    size_t beginCursorIndex) {
  const Composition::Marking marking = composition_.marking(beginCursorIndex);

  std::string status;
  switch (marking.status) {
    case kMcbMarkingUnavailableWithFontAnnotation:
      status = localizedStrings_->markingNotAvailableInFontAnnotationMode();
      break;
    case kMcbMarkingTooShort:
      status = localizedStrings_->syllablesRequired(marking.readingLimit);
      break;
    case kMcbMarkingTooLong:
      status = localizedStrings_->syllablesMaximum(marking.readingLimit);
      break;
    case kMcbMarkingAlreadyExists:
      status = localizedStrings_->phraseAlreadyExists();
      break;
    case kMcbMarkingAddable:
      status = localizedStrings_->pressEnterToAddThePhrase();
      break;
  }

  std::string tooltip = localizedStrings_->markedWithSyllablesAndStatus(
      marking.marked, marking.spokenReading, status);
  return std::make_unique<InputStates::Marking>(
      marking.text, marking.cursor, tooltip, beginCursorIndex, marking.head,
      marking.marked, marking.tail, marking.reading,
      marking.status == kMcbMarkingAddable);
}

std::unique_ptr<InputStates::AssociatedPhrases>
KeyHandler::buildAssociatedPhrasesState(
    std::unique_ptr<InputStates::NotEmpty> previousState,
    size_t prefixCursorIndex, std::string prefixCombinedReading,
    std::string prefixValue, size_t selectedCandidateIndex,
    bool autoTriggered) {
  const auto candidates =
      composition_.completions(prefixCombinedReading, prefixValue);
  if (candidates.empty()) {
    return nullptr;
  }
  return std::make_unique<InputStates::AssociatedPhrases>(
      std::move(previousState), prefixCursorIndex, prefixCombinedReading,
      prefixValue, selectedCandidateIndex, candidates, autoTriggered);
}

std::unique_ptr<InputStates::AssociatedPhrases>
KeyHandler::buildAssociatedPhrasesStateFromCandidateChoosingState(
    std::unique_ptr<InputStates::NotEmpty> previousState,
    size_t candidateCursorIndex, std::string prefixCombinedReading,
    std::string prefixValue, size_t selectedCandidateIndex) {
  return buildAssociatedPhrasesState(
      std::move(previousState),
      computeActualCandidateCursorIndex(candidateCursorIndex),
      prefixCombinedReading, prefixValue, selectedCandidateIndex, false);
}

std::unique_ptr<InputStates::AssociatedPhrasesPlain>
KeyHandler::buildAssociatedPhrasesPlainState(const std::string& reading,
                                             const std::string& value) {
  const auto candidates = composition_.completionEndings(reading, value);
  if (candidates.empty()) {
    return nullptr;
  }
  return std::make_unique<InputStates::AssociatedPhrasesPlain>(candidates);
}

// Dictionary services removed.

size_t KeyHandler::actualCandidateCursorIndex() {
  return computeActualCandidateCursorIndex(composition_.cursor());
}

size_t KeyHandler::computeActualCandidateCursorIndex(size_t index) {
  return composition_.candidatePosition(index);
}

size_t KeyHandler::candidateCursorIndex() { return composition_.cursor(); }

void KeyHandler::setCandidateCursorIndex(size_t newCursor) {
  composition_.setCursor(newCursor);
}

bool KeyHandler::ordersCandidatesByUsage() const {
  return candidateUsageOrderEnabled_ &&
         inputMode_ == McBopomofo::InputMode::McBopomofo;
}

#pragma endregion Build_States

std::unique_ptr<InputStates::SelectingDictionary>
KeyHandler::buildSelectingDictionaryState(
    std::unique_ptr<InputStates::NotEmpty> nonEmptyState,
    const std::string& selectedPhrase, size_t selectedIndex) {
  return std::make_unique<InputStates::SelectingDictionary>(
      std::move(nonEmptyState), selectedPhrase, selectedIndex,
      dictionaryServices_.menuForPhrase(selectedPhrase));
}

}  // namespace McBopomofo
