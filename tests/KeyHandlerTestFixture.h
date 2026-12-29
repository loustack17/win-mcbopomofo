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

#ifndef TESTS_KEYHANDLERTESTFIXTURE_H_
#define TESTS_KEYHANDLERTESTFIXTURE_H_

#include <gtest/gtest.h>

#include <memory>
#include <string>
#include <utility>
#include <vector>

#include "KeyHandler.h"
#include "LanguageModelLoader.h"
#include "McBopomofoLM.h"
#include "ParselessPhraseDB.h"

namespace McBopomofo {

class TestLocalizedStrings : public LocalizedStrings {
 public:
  std::string cursorIsBetweenSyllables(const std::string&,
                                       const std::string&) override {
    return "";
  }
  std::string bopomofoFontAnnotationModeTooltip(bool, bool) override {
    return "";
  }
  std::string syllablesRequired(size_t) override { return ""; }
  std::string syllablesMaximum(size_t) override { return ""; }
  std::string phraseAlreadyExists() override { return ""; }
  std::string pressEnterToAddThePhrase() override { return ""; }
  std::string markedWithSyllablesAndStatus(const std::string&,
                                           const std::string&,
                                           const std::string&) override {
    return "";
  }
  std::string markingNotAvailableInFontAnnotationMode() override { return ""; }
};

class TestUserPhraseAdder : public UserPhraseAdder {
 public:
  void addUserPhrase(const std::string_view&,
                     const std::string_view&) override {}
  void removeUserPhrase(const std::string_view&,
                        const std::string_view&) override {}
};

// Drives a KeyHandler with the standard layout and an in-memory dictionary.
class KeyHandlerTest : public ::testing::Test {
 protected:
  // The dictionary is read in place, so `model` must outlive the handler.
  template <size_t N>
  static std::unique_ptr<KeyHandler> makeKeyHandler(
      const char (&model)[N],
      std::shared_ptr<McBopomofoLM> lm = std::make_shared<McBopomofoLM>()) {
    lm->loadLanguageModel(std::make_unique<ParselessPhraseDB>(model, N));
    return std::make_unique<KeyHandler>(
        std::move(lm), nullptr, std::make_shared<TestUserPhraseAdder>(),
        std::make_unique<TestLocalizedStrings>());
  }

  // Types the keys into an empty composing buffer.
  void enter(const std::string& keys) {
    keyHandler_->reset();
    state_ = std::make_unique<InputStates::Empty>();
    for (char c : keys) {
      press(Key::asciiKey(c));
    }
  }

  void press(const Key& key) {
    keyHandler_->handle(
        key, state_.get(),
        [this](std::unique_ptr<InputState> next) { state_ = std::move(next); },
        []() {});
  }

  std::vector<InputStates::ChoosingCandidate::Candidate> candidates() {
    auto* state = dynamic_cast<InputStates::NotEmpty*>(state_.get());
    return keyHandler_->buildChoosingCandidateState(state, 0)->candidates;
  }

  std::vector<std::string> values() {
    std::vector<std::string> result;
    for (const auto& candidate : candidates()) {
      result.push_back(candidate.value);
    }
    return result;
  }

  using Values = std::vector<std::string>;

  std::unique_ptr<KeyHandler> keyHandler_;
  std::unique_ptr<InputState> state_;
};

}  // namespace McBopomofo

#endif  // TESTS_KEYHANDLERTESTFIXTURE_H_
