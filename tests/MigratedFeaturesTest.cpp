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

#include <gtest/gtest.h>

#include <ctime>
#include <memory>
#include <string>

#include "KeyHandlerTestFixture.h"

using namespace McBopomofo;

namespace {

constexpr char kModel[] = R"(
# format org.openvanilla.mcbopomofo.sorted
_number_12 XII 0.0
_number_12 ⑫ 0.0
_punctuation_< ， 0.0
ㄊㄧㄢ 天 -1.0
ㄋㄧˇ 你 -1.0
ㄋㄧˇ-ㄏㄠˇ 你好 -1.0
ㄏㄠˇ 好 -1.0
ㄐㄧㄣ 今 -1.0
ㄐㄧㄣ-ㄊㄧㄢ 今天 -1.0
ㄐㄧㄣ-ㄊㄧㄢ MACRO@THIS_YEAR_ROC -8
ㄐㄧㄣ-ㄊㄧㄢ MACRO@UNKNOWN -8
)";

constexpr char kHomophones[] = R"(
# format org.openvanilla.mcbopomofo.sorted
ㄋㄧˇ 你 -1.0
ㄋㄧˇ 妳 -2.0
ㄐㄧㄣ 今 -1.0
)";

constexpr char kNiHao[] = "su3cl3";
constexpr char kJinTian[] = "rup wu0 ";

std::string CurrentRocYear() {
  const std::time_t now = std::time(nullptr);
  const int year = std::localtime(&now)->tm_year + 1900;
  return "民國" + std::to_string(year - 1911) + "年";
}

class MigratedFeaturesTest : public KeyHandlerTest {
 protected:
  void SetUp() override { keyHandler_ = makeKeyHandler(kModel); }

  std::string brailleOutput(KeyHandlerCtrlEnter behavior) {
    keyHandler_->setCtrlEnterKeyBehavior(behavior);
    enter(kNiHao);
    // Punctuation typed at the end would commit the buffer.
    press(Key::namedKey(Key::KeyName::HOME));
    press(Key::asciiKey('<'));
    press(Key::asciiKey(Key::RETURN, false, /*ctrlPressed=*/true));
    auto* committing = dynamic_cast<InputStates::Committing*>(state_.get());
    return committing != nullptr ? committing->text : "";
  }

  void startNumberInput() {
    errors_ = 0;
    state_ = std::make_unique<InputStates::NumberInput>("", Values());
  }

  void typeNumber(const std::string& keys) {
    for (char c : keys) {
      pressInNumberInput(Key::asciiKey(c));
    }
  }

  void pressInNumberInput(const Key& key) {
    auto* state = dynamic_cast<InputStates::NumberInput*>(state_.get());
    ASSERT_NE(state, nullptr);
    keyHandler_->handleNumberInput(
        key, state,
        [this](std::unique_ptr<InputState> next) { state_ = std::move(next); },
        [this]() { ++errors_; });
  }

  InputStates::NumberInput& numberState() {
    return dynamic_cast<InputStates::NumberInput&>(*state_);
  }

  int errors_ = 0;
};

TEST_F(MigratedFeaturesTest, CtrlEnterCommitsBraille) {
  EXPECT_EQ(brailleOutput(KeyHandlerCtrlEnter::OutputTaiwanBrailleUnicode),
            "⠆⠝⠡⠈⠗⠩⠈");
  EXPECT_EQ(brailleOutput(KeyHandlerCtrlEnter::OutputTaiwanBrailleAscii),
            "2n*`r%`");
}

TEST_F(MigratedFeaturesTest, NumberCandidatesFollowTypingAndBackspace) {
  const Values twelve = {"一十二", "壹拾貳", "XII",         "Ⅻ",
                         "ⅻ",      "⑫",      "〡二\n十單位"};
  startNumberInput();
  typeNumber("12");
  EXPECT_EQ(numberState().composingBuffer, "[數字] 12");
  EXPECT_EQ(numberState().candidates, twelve);

  typeNumber(".5");
  EXPECT_EQ(numberState().candidates,
            (Values{"一十二點五", "壹拾貳點伍", "〡二〥\n十單位"}));
  typeNumber(".");
  EXPECT_EQ(numberState().number, "12.5");
  EXPECT_EQ(errors_, 1);

  pressInNumberInput(Key::asciiKey(Key::BACKSPACE));
  pressInNumberInput(Key::asciiKey(Key::BACKSPACE));
  EXPECT_EQ(numberState().number, "12");
  EXPECT_EQ(numberState().candidates, twelve);

  pressInNumberInput(Key::asciiKey(Key::BACKSPACE));
  pressInNumberInput(Key::asciiKey(Key::BACKSPACE));
  EXPECT_EQ(numberState().number, "");
  EXPECT_TRUE(numberState().candidates.empty());
}

TEST_F(MigratedFeaturesTest, NumberInputStopsAt21Digits) {
  const std::string longest = "1" + std::string(20, '0');
  startNumberInput();
  typeNumber(longest);
  EXPECT_EQ(errors_, 0);
  typeNumber("0");
  EXPECT_EQ(errors_, 1);
  EXPECT_EQ(numberState().number, longest);
  EXPECT_EQ(numberState().candidates, (Values{"一垓", "壹垓", "〡垓單位"}));
}

TEST_F(MigratedFeaturesTest, DictionaryMacrosAreExpandedOrHidden) {
  // Typing expands the macro, and the year may change meanwhile.
  const std::string yearBefore = CurrentRocYear();
  enter(kJinTian);
  press(Key::namedKey(Key::KeyName::HOME));
  const Values offered = values();
  const std::string yearAfter = CurrentRocYear();
  ASSERT_EQ(offered.size(), 3u);
  EXPECT_EQ(offered[0], "今天");
  EXPECT_TRUE(offered[1] == yearBefore || offered[1] == yearAfter)
      << offered[1];
  EXPECT_EQ(offered[2], "今");
}

TEST_F(MigratedFeaturesTest, LeavingHanyuPinyinRestoresBopomofoTyping) {
  keyHandler_->setKeyboardLayout(KeyboardLayout::HanyuPinyin);
  press(Key::asciiKey('n'));
  keyHandler_->setKeyboardLayout(KeyboardLayout::Standard);
  for (char c : std::string("su3")) {
    press(Key::asciiKey(c));
  }
  auto* inputting = dynamic_cast<InputStates::Inputting*>(state_.get());
  ASSERT_NE(inputting, nullptr);
  EXPECT_EQ(inputting->composingBuffer, "你");
}

TEST_F(MigratedFeaturesTest, ASelectedCandidateIsSuggestedInTheSameContext) {
  keyHandler_ = makeKeyHandler(kHomophones);
  enter("rup su3");
  press(Key::namedKey(Key::KeyName::DOWN));
  auto* choosing = dynamic_cast<InputStates::ChoosingCandidate*>(state_.get());
  ASSERT_NE(choosing, nullptr);
  ASSERT_EQ(choosing->candidates.size(), 2u);
  const auto other = choosing->candidates[1];
  keyHandler_->candidateSelected(
      other, choosing->originalCursor,
      [this](std::unique_ptr<InputState> next) { state_ = std::move(next); });
  press(Key::asciiKey(Key::RETURN));
  auto* committing = dynamic_cast<InputStates::Committing*>(state_.get());
  ASSERT_NE(committing, nullptr);
  EXPECT_EQ(committing->text, "今妳");

  const auto composed = [this](const std::string& keys) {
    enter(keys);
    auto* inputting = dynamic_cast<InputStates::Inputting*>(state_.get());
    return inputting != nullptr ? inputting->composingBuffer : "";
  };
  EXPECT_EQ(composed("rup su3"), "今妳");
  EXPECT_EQ(composed("su3"), "你");
}

}  // namespace
