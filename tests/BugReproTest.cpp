#include <gtest/gtest.h>

#include <filesystem>
#include <memory>
#include <string>

#include "InputController.h"
#include "LanguageModelLoader.h"
#include "McBopomofoLM.h"
#include "UIInterface.h"
#include "WindowsKeyBridge.h"

using namespace McBopomofo;

class MockUI : public UIInterface {
 public:
  void reset() override { resetCalled = true; }
  void commitString(const std::string& text) override {
    committedString = text;
  }
  void update(const IPC::StateUpdatePayload& state) override {
    lastState = state;
    updateCount++;
  }

  bool resetCalled = false;
  std::string committedString;
  IPC::StateUpdatePayload lastState;
  int updateCount = 0;
};

InputController::LocalizedStrings TestStrings() {
  InputController::LocalizedStrings strings;
  strings.boost = "Boost";
  strings.exclude = "Exclude";
  strings.cancel = "Cancel";
  strings.boostPrompt = "Boost?";
  strings.excludePrompt = "Exclude?";
  return strings;
}

class RecordingUserPhraseAdder : public UserPhraseAdder {
 public:
  void addUserPhrase(const std::string_view& reading,
                     const std::string_view& phrase) override {
    added = std::string(reading) + " " + std::string(phrase);
  }
  void removeUserPhrase(const std::string_view&,
                        const std::string_view&) override {}

  std::string added;
};

class BugReproTest : public ::testing::Test {
 protected:
  void SetUp() override {
    lm = std::make_shared<McBopomofoLM>();
    // We don't necessarily need to load a full LM for these state-based bugs,
    // unless it's needed for the converter.

    phraseAdder = std::make_shared<RecordingUserPhraseAdder>();
    ui = std::make_unique<MockUI>();
    controller = std::make_unique<InputController>(lm, nullptr, phraseAdder,
                                                   ui.get(), TestStrings());
    controller->setChineseConversionEnabled(true);
  }

  bool isEmptyShown() const {
    return ui->lastState.composingBuffer.empty() &&
           ui->lastState.candidates.empty();
  }

  std::shared_ptr<McBopomofoLM> lm;
  std::shared_ptr<RecordingUserPhraseAdder> phraseAdder;
  std::unique_ptr<MockUI> ui;
  std::unique_ptr<InputController> controller;
};

TEST_F(BugReproTest, JumpToBig5State) {
  // Manually trigger Ctrl+backslash then select Big5 (index 0)
  controller->handleKey(Key::asciiKey('\\', false, true));

  // Check if it's in SelectingFeature state
  ASSERT_EQ(ui->lastState.composingBuffer, "");
  ASSERT_GE(ui->lastState.candidates.size(), 4u);
  ASSERT_EQ(ui->lastState.candidates[0], "Big5 輸入");

  // Select Big5 (first feature)
  controller->selectCandidate(0);

  // Now it should be in Big5 state
  EXPECT_EQ(ui->lastState.composingBuffer, "[Big5碼] ");
}

TEST_F(BugReproTest, JumpToIcuTransformInputState) {
  controller->handleKey(Key::asciiKey('\\', false, true));

  // Select ICU transform (fourth feature, index 3)
  controller->selectCandidate(3);

  EXPECT_EQ(ui->lastState.composingBuffer, "[文字轉換] ");
}

TEST_F(BugReproTest, IcuTransformInputTransliteration) {
  controller->handleKey(Key::asciiKey('\\', false, true));
  controller->selectCandidate(3);  // Enter IcuTransformInput

  EXPECT_EQ(ui->lastState.composingBuffer, "[文字轉換] ");

  // Type 'a'
  controller->handleKey(Key::asciiKey('a', false, false));
  EXPECT_EQ(ui->lastState.composingBuffer, "[文字轉換] a");
  // "Latin-Hiragana" for 'a' is "あ"
  ASSERT_GE(ui->lastState.candidates.size(), 1u);
  EXPECT_EQ(ui->lastState.candidates[0], "あ");

  // Select candidate 'あ' (index 0)
  controller->selectCandidate(0);
  EXPECT_EQ(ui->committedString, "あ");
}

TEST_F(BugReproTest, IcuTransformInputSelectionStyle) {
  controller->handleKey(Key::asciiKey('\\', false, true));
  controller->selectCandidate(3);  // Enter IcuTransformInput

  controller->handleKey(Key::asciiKey('a', false, false));
  EXPECT_EQ(ui->lastState.selectionStyle,
            IPC::CandidateSelectionStyle::kShiftDigits);
}

TEST_F(BugReproTest, SelectingDateMacroCrashRepro) {
  controller->handleKey(Key::asciiKey('\\', false, true));

  // Select Date/Time (index 1)
  controller->selectCandidate(1);

  // Should be in SelectingDateMacro state
  ASSERT_GT(ui->lastState.candidates.size(), 0u);

  // Select the first candidate (Today Short)
  // This is where it's reported to crash.
  ASSERT_NO_THROW(controller->selectCandidate(0));

  // It should have committed something
  EXPECT_FALSE(ui->committedString.empty());
  // Since ui->Update is not called for Empty state (ui->Reset is called
  // instead), we check ui->resetCalled.
  EXPECT_TRUE(ui->resetCalled);
}

TEST_F(BugReproTest, SpacePagesSelectingDateMacroCandidates) {
  ASSERT_TRUE(controller->handleKey(Key::asciiKey('\\', false, true)));
  ASSERT_EQ(ui->lastState.candidates[1], "日期與時間");
  controller->selectCandidate(1);  // Date/Time

  ASSERT_GT(static_cast<int>(ui->lastState.candidates.size()), 9);
  ASSERT_EQ(controller->candidateIndex(), 0);

  int previousUpdateCount = ui->updateCount;
  EXPECT_TRUE(controller->handleKey(Key::asciiKey(Key::SPACE, false, false)));
  EXPECT_EQ(controller->candidateIndex(), 9);
  EXPECT_GT(ui->updateCount, previousUpdateCount);
  EXPECT_GT(static_cast<int>(ui->lastState.candidates.size()), 9);
}

TEST_F(BugReproTest, EscInSelectingFeatureReturnsToEmpty) {
  controller->handleKey(Key::asciiKey('\\', false, true));
  ASSERT_EQ(ui->lastState.candidates[0], "Big5 輸入");

  controller->handleKey(Key::asciiKey(Key::ESC, false, false));

  // It should be back to Empty state.
  // Leaving for the Empty state calls ui->reset() and then shows nothing.
  EXPECT_TRUE(ui->resetCalled);
  EXPECT_TRUE(isEmptyShown());
}

TEST_F(BugReproTest, BackspaceInSelectingFeatureReturnsToEmpty) {
  ui->resetCalled = false;  // Reset for this test
  controller->handleKey(Key::asciiKey('\\', false, true));
  ASSERT_EQ(ui->lastState.candidates[0], "Big5 輸入");

  controller->handleKey(Key::asciiKey(Key::BACKSPACE, false, false));

  EXPECT_TRUE(ui->resetCalled);
  EXPECT_TRUE(isEmptyShown());
}

class DirectPunctuationTest : public BugReproTest {
 protected:
  void SetUp() override {
    BugReproTest::SetUp();
    static constexpr char model[] = R"(
# format org.openvanilla.mcbopomofo.sorted
_half_punctuation_! ! -9.0
_half_punctuation_! ！ -1.0
_half_punctuation_, , -1.0
_half_punctuation_< , -1.0
_punctuation_, ， -1.0
_punctuation_< ， -1.0
ㄋㄧ 你 -1.0
ㄋㄧˇ 你 -1.0
)";
    lm->loadLanguageModel(model, sizeof(model));
    controller->setChooseCandidateUsingSpace(false);
  }

  void composeChinese() {
    ASSERT_TRUE(controller->handleKey(Key::asciiKey('s', false, false)));
    ASSERT_TRUE(controller->handleKey(Key::asciiKey('u', false, false)));
    ASSERT_TRUE(controller->handleKey(Key::asciiKey('3', false, false)));
    ASSERT_EQ(ui->lastState.composingBuffer, "你");
  }
};

TEST_F(DirectPunctuationTest,
       StandaloneFullWidthPunctuationCommitsImmediately) {
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_EQ(ui->committedString, "，");
  EXPECT_TRUE(isEmptyShown());
}

TEST_F(DirectPunctuationTest,
       StandaloneHalfWidthPunctuationCommitsImmediately) {
  controller->setHalfWidthPunctuationEnabled(true);
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_EQ(ui->committedString, ",");
  EXPECT_TRUE(isEmptyShown());
}

TEST_F(DirectPunctuationTest, PunctuationCommitsPendingChineseTogether) {
  composeChinese();
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_EQ(ui->committedString, "你，");
  EXPECT_TRUE(isEmptyShown());
}

TEST_F(DirectPunctuationTest, SpaceCommitsPendingChineseTogether) {
  composeChinese();
  EXPECT_TRUE(controller->handleKey(Key::asciiKey(Key::SPACE, false, false)));
  EXPECT_EQ(ui->committedString, "你 ");
  EXPECT_TRUE(isEmptyShown());
}

TEST_F(DirectPunctuationTest, EmptySpacePassesThroughToApplication) {
  EXPECT_FALSE(controller->handleKey(Key::asciiKey(Key::SPACE, false, false)));
  EXPECT_TRUE(ui->committedString.empty());
}

TEST_F(DirectPunctuationTest, PunctuationDoesNotCommitUnfinishedReading) {
  ASSERT_TRUE(controller->handleKey(Key::asciiKey('s', false, false)));
  ASSERT_EQ(ui->lastState.composingBuffer, "ㄋ");
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_TRUE(ui->committedString.empty());
  EXPECT_EQ(ui->lastState.composingBuffer, "ㄋ");
}

TEST_F(DirectPunctuationTest, RepeatedPunctuationSelectionKeepsComposition) {
  controller->setRepeatedPunctuationToSelectCandidateEnabled(true);
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_TRUE(ui->committedString.empty());
  EXPECT_EQ(ui->lastState.composingBuffer, "，");
}

TEST_F(DirectPunctuationTest, PunctuationInsideChineseKeepsComposition) {
  composeChinese();
  ASSERT_TRUE(controller->handleKey(Key(0, Key::KeyName::LEFT)));
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_TRUE(ui->committedString.empty());
  EXPECT_EQ(ui->lastState.composingBuffer, "，你");
}

TEST_F(DirectPunctuationTest, HsuPunctuationCommitsImmediately) {
  controller->setKeyboardLayout(KeyboardLayout::Hsu);
  EXPECT_TRUE(controller->handleKey(Key::asciiKey(',', false, false)));
  EXPECT_EQ(ui->committedString, "，");
}

TEST_F(DirectPunctuationTest, UnchangedHsuHalfWidthPunctuationPassesToHost) {
  controller->setKeyboardLayout(KeyboardLayout::Hsu);
  controller->setHalfWidthPunctuationEnabled(true);
  EXPECT_FALSE(controller->handleKey(Key::asciiKey(',', false, false)));
  EXPECT_TRUE(ui->committedString.empty());
  EXPECT_TRUE(isEmptyShown());
}

TEST_F(DirectPunctuationTest,
       HalfWidthPunctuationCommitsPendingChineseTogether) {
  controller->setHalfWidthPunctuationEnabled(true);
  composeChinese();
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_EQ(ui->committedString, "你,");
}

TEST_F(DirectPunctuationTest, HalfWidthPassthroughUsesHighestScoredCandidate) {
  controller->setHalfWidthPunctuationEnabled(true);
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('!', false, false)));
  EXPECT_EQ(ui->committedString, "！");
}

TEST_F(DirectPunctuationTest, SpaceStillCompletesUnfinishedReading) {
  ASSERT_TRUE(controller->handleKey(Key::asciiKey('s', false, false)));
  ASSERT_TRUE(controller->handleKey(Key::asciiKey('u', false, false)));
  EXPECT_TRUE(controller->handleKey(Key::asciiKey(Key::SPACE, false, false)));
  EXPECT_TRUE(ui->committedString.empty());
  EXPECT_EQ(ui->lastState.composingBuffer, "你");
}

TEST_F(DirectPunctuationTest, CandidateSpaceStillPagesCandidates) {
  controller->setChooseCandidateUsingSpace(true);
  composeChinese();
  EXPECT_TRUE(controller->handleKey(Key::asciiKey(Key::SPACE, false, false)));
  EXPECT_TRUE(ui->committedString.empty());
  EXPECT_FALSE(ui->lastState.candidates.empty());
}

class ShiftLetterTest : public DirectPunctuationTest {
 protected:
  void SetUp() override {
    DirectPunctuationTest::SetUp();
    static const std::string model = [] {
      std::string data = "# format org.openvanilla.mcbopomofo.sorted\n";
      for (char letter = 'A'; letter <= 'Z'; ++letter) {
        const std::string reading = "_letter_" + std::string(1, letter);
        data +=
            reading + " " + static_cast<char>(letter + 'a' - 'A') + " 0.0\n";
        data += reading + " " + letter + " -1.0\n";
      }
      for (char digit = '0'; digit <= '9'; ++digit) {
        data += "_numpad_" + std::string(1, digit) + " " + digit + " 0.0\n";
      }
      return data + "_punctuation_! ！ -1.0\nㄋㄧ 你 -1.0\nㄋㄧˇ 你 -1.0\n";
    }();
    lm->loadLanguageModel(model.data(), model.size());
  }

  Key shiftedLetter(char letter) {
    IPC::KeyEventPayload payload{};
    payload.vk = static_cast<unsigned>(letter);
    payload.ascii = static_cast<unsigned>(letter);
    payload.shift = true;
    return mapIpcKey(payload);
  }
};

class KeyboardLayoutTest
    : public ShiftLetterTest,
      public ::testing::WithParamInterface<KeyboardLayout> {
 protected:
  void SetUp() override {
    ShiftLetterTest::SetUp();
    controller->setKeyboardLayout(GetParam());
  }

  std::string literalDigits() const {
    if (GetParam() == KeyboardLayout::Standard ||
        GetParam() == KeyboardLayout::IBM) {
      return "";
    }
    return GetParam() == KeyboardLayout::ETen ? "56" : "0123456789";
  }

  Key digitKey(char digit, bool numberPad = false) {
    IPC::KeyEventPayload payload{};
    payload.vk = numberPad ? VK_NUMPAD0 + digit - '0' : digit;
    payload.ascii = static_cast<unsigned>(digit);
    return mapIpcKey(payload);
  }

  static std::string keysForNi(KeyboardLayout layout) {
    switch (layout) {
      case KeyboardLayout::Standard:
        return "su3";
      case KeyboardLayout::ETen:
        return "ne3";
      case KeyboardLayout::Hsu:
        return "nef";
      case KeyboardLayout::ETen26:
        return "nej";
      case KeyboardLayout::IBM:
        return "7a,";
      case KeyboardLayout::HanyuPinyin:
        return "ni3";
    }
    return "";
  }

  void composeChineseForLayout() {
    const std::string keys = keysForNi(GetParam());
    ASSERT_FALSE(keys.empty());
    for (char key : keys) {
      ASSERT_TRUE(controller->handleKey(Key::asciiKey(key)));
    }
    ASSERT_EQ(ui->lastState.composingBuffer, "你");
  }
};

TEST_P(KeyboardLayoutTest, UppercaseSettingCommitsAllLettersFromEmptyState) {
  controller->setPutLowercaseLettersToComposingBuffer(false);
  for (char letter = 'A'; letter <= 'Z'; ++letter) {
    SCOPED_TRACE(letter);
    ASSERT_TRUE(controller->handleKey(shiftedLetter(letter)));
    EXPECT_EQ(ui->committedString, std::string(1, letter));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
  }
}

TEST_P(KeyboardLayoutTest, LowercaseSettingCommitsAllLettersFromEmptyState) {
  controller->setPutLowercaseLettersToComposingBuffer(true);
  for (char letter = 'A'; letter <= 'Z'; ++letter) {
    SCOPED_TRACE(letter);
    ASSERT_TRUE(controller->handleKey(shiftedLetter(letter)));
    EXPECT_EQ(ui->committedString,
              std::string(1, static_cast<char>(letter + 'a' - 'A')));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
  }
}

TEST_P(KeyboardLayoutTest,
       UppercaseSettingCommitsPendingChineseWithAllLetters) {
  controller->setPutLowercaseLettersToComposingBuffer(false);
  for (char letter = 'A'; letter <= 'Z'; ++letter) {
    SCOPED_TRACE(letter);
    ASSERT_NO_FATAL_FAILURE(composeChineseForLayout());
    ASSERT_TRUE(controller->handleKey(shiftedLetter(letter)));
    EXPECT_EQ(ui->committedString, "你" + std::string(1, letter));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
  }
}

TEST_P(KeyboardLayoutTest,
       LowercaseSettingCommitsPendingChineseWithAllLetters) {
  controller->setPutLowercaseLettersToComposingBuffer(true);
  for (char letter = 'A'; letter <= 'Z'; ++letter) {
    SCOPED_TRACE(letter);
    ASSERT_NO_FATAL_FAILURE(composeChineseForLayout());
    ASSERT_TRUE(controller->handleKey(shiftedLetter(letter)));
    EXPECT_EQ(ui->committedString,
              "你" + std::string(1, static_cast<char>(letter + 'a' - 'A')));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
  }
}

TEST_P(KeyboardLayoutTest, OrdinaryChineseInputStillCommits) {
  ASSERT_NO_FATAL_FAILURE(composeChineseForLayout());
  IPC::KeyEventPayload payload{};
  payload.vk = VK_RETURN;
  ASSERT_TRUE(controller->handleKey(mapIpcKey(payload)));
  EXPECT_EQ(ui->committedString, "你");
}

TEST_P(KeyboardLayoutTest, TopRowDigitsCommitFromEmptyState) {
  for (char digit : literalDigits()) {
    SCOPED_TRACE(digit);
    ASSERT_TRUE(controller->handleKey(digitKey(digit)));
    EXPECT_EQ(ui->committedString, std::string(1, digit));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
  }
}

TEST_P(KeyboardLayoutTest, TopRowDigitsCommitPendingChinese) {
  for (char digit : literalDigits()) {
    SCOPED_TRACE(digit);
    ASSERT_NO_FATAL_FAILURE(composeChineseForLayout());
    ASSERT_TRUE(controller->handleKey(digitKey(digit)));
    EXPECT_EQ(ui->committedString, "你" + std::string(1, digit));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
  }
}

TEST_P(KeyboardLayoutTest, TopRowDigitsDoNotDependOnNumberPadEntries) {
  constexpr char model[] = R"(
# format org.openvanilla.mcbopomofo.sorted
_numpad_1 １ 10.0
ㄋㄧ 你 -1.0
ㄋㄧˇ 你 -1.0
ㄋㄧˇ-1 changed 10.0
)";
  lm->loadLanguageModel(model, sizeof(model));
  for (char digit : literalDigits()) {
    SCOPED_TRACE(digit);
    ASSERT_NO_FATAL_FAILURE(composeChineseForLayout());
    ASSERT_TRUE(controller->handleKey(digitKey(digit)));
    EXPECT_EQ(ui->committedString, "你" + std::string(1, digit));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
  }
}

TEST_F(ShiftLetterTest, LiteralDigitsIgnoreUserPhrasesAndConverters) {
  constexpr char userPhrases[] = "１ 1\n";
  constexpr char excludedPhrases[] = "1 1\n";
  lm->loadUserPhrases(userPhrases, sizeof(userPhrases));
  lm->loadExcludedPhrases(excludedPhrases, sizeof(excludedPhrases));
  lm->setExternalConverter([](const std::string&) { return "changed"; });
  lm->setExternalConverterEnabled(true);
  for (char digit = '0'; digit <= '9'; ++digit) {
    SCOPED_TRACE(digit);
    const std::string literal(1, digit);
    ASSERT_TRUE(lm->hasUnigrams(literal));
    const auto unigrams = lm->getUnigrams(literal);
    ASSERT_EQ(unigrams.size(), 1u);
    EXPECT_EQ(unigrams[0].value, literal);
  }
  EXPECT_TRUE(lm->hasUnigrams(" "));
  ASSERT_EQ(lm->getUnigrams(" ").size(), 1u);
  EXPECT_EQ(lm->getUnigrams(" ")[0].value, " ");
  EXPECT_FALSE(lm->hasUnigrams("01"));
  EXPECT_TRUE(lm->getUnigrams("01").empty());
}

TEST_P(KeyboardLayoutTest, TopRowDigitsCommitInPlainBopomofoMode) {
  controller->setInputMode(InputMode::PlainBopomofo);
  for (char digit : literalDigits()) {
    SCOPED_TRACE(digit);
    ASSERT_TRUE(controller->handleKey(digitKey(digit)));
    EXPECT_EQ(ui->committedString, std::string(1, digit));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
    EXPECT_TRUE(ui->lastState.candidates.empty());
  }
}

TEST_P(KeyboardLayoutTest, ShiftedDigitStillOutputsPunctuation) {
  IPC::KeyEventPayload payload{};
  payload.vk = '1';
  payload.ascii = '!';
  payload.shift = true;
  ASSERT_TRUE(controller->handleKey(mapIpcKey(payload)));
  EXPECT_EQ(ui->committedString, "！");
  EXPECT_TRUE(ui->lastState.composingBuffer.empty());
}

TEST_P(KeyboardLayoutTest, TopRowDigitsIgnoreRepeatedPunctuationSetting) {
  controller->setRepeatedPunctuationToSelectCandidateEnabled(true);
  for (char digit : literalDigits()) {
    SCOPED_TRACE(digit);
    ASSERT_NO_FATAL_FAILURE(composeChineseForLayout());
    ASSERT_TRUE(controller->handleKey(digitKey(digit)));
    EXPECT_EQ(ui->committedString, "你" + std::string(1, digit));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
  }
}

TEST_P(KeyboardLayoutTest, TopRowDigitsInsideChineseKeepComposition) {
  for (char digit : literalDigits()) {
    SCOPED_TRACE(digit);
    ui->committedString.clear();
    ASSERT_NO_FATAL_FAILURE(composeChineseForLayout());
    ASSERT_TRUE(controller->handleKey(Key::namedKey(Key::KeyName::LEFT)));
    ASSERT_TRUE(controller->handleKey(digitKey(digit)));
    EXPECT_TRUE(ui->committedString.empty());
    EXPECT_EQ(ui->lastState.composingBuffer, std::string(1, digit) + "你");
    EXPECT_EQ(ui->lastState.cursorIndex, 1);
    ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::RETURN)));
    EXPECT_EQ(ui->committedString, std::string(1, digit) + "你");
  }
}

TEST_P(KeyboardLayoutTest, MappedDigitsStillEnterPhoneticReadings) {
  for (char digit = '0'; digit <= '9'; ++digit) {
    if (literalDigits().find(digit) != std::string::npos) {
      continue;
    }
    SCOPED_TRACE(digit);
    ASSERT_TRUE(controller->handleKey(digitKey(digit)));
    EXPECT_TRUE(ui->committedString.empty());
    EXPECT_FALSE(ui->lastState.composingBuffer.empty());
    EXPECT_EQ(ui->lastState.composingBuffer.find(digit), std::string::npos);
    ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::ESC)));
  }
}

TEST_P(KeyboardLayoutTest, CandidateDigitsStillSelectChinese) {
  ASSERT_NO_FATAL_FAILURE(composeChineseForLayout());
  ASSERT_TRUE(controller->handleKey(Key::namedKey(Key::KeyName::DOWN)));
  ASSERT_FALSE(ui->lastState.candidates.empty());
  ASSERT_TRUE(controller->handleKey(digitKey('1')));
  EXPECT_TRUE(ui->committedString.empty());
  EXPECT_EQ(ui->lastState.composingBuffer, "你");
  EXPECT_TRUE(ui->lastState.candidates.empty());
  ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::RETURN)));
  EXPECT_EQ(ui->committedString, "你");
}

TEST_P(KeyboardLayoutTest, NumberPadDigitsKeepExistingCompositionBehavior) {
  for (char digit = '0'; digit <= '9'; ++digit) {
    SCOPED_TRACE(digit);
    ui->committedString.clear();
    ASSERT_NO_FATAL_FAILURE(composeChineseForLayout());
    ASSERT_TRUE(controller->handleKey(digitKey(digit, true)));
    EXPECT_TRUE(ui->committedString.empty());
    EXPECT_EQ(ui->lastState.composingBuffer, "你" + std::string(1, digit));
    ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::RETURN)));
    EXPECT_EQ(ui->committedString, "你" + std::string(1, digit));
  }
}

TEST_F(ShiftLetterTest, TopRowDigitDoesNotCommitUnfinishedHsuReading) {
  controller->setKeyboardLayout(KeyboardLayout::Hsu);
  ASSERT_TRUE(controller->handleKey(Key::asciiKey('b')));
  ASSERT_EQ(ui->lastState.composingBuffer, "ㄅ");
  for (char digit = '0'; digit <= '9'; ++digit) {
    SCOPED_TRACE(digit);
    EXPECT_TRUE(controller->handleKey(Key::asciiKey(digit)));
    EXPECT_TRUE(ui->committedString.empty());
    EXPECT_EQ(ui->lastState.composingBuffer, "ㄅ");
  }
}
INSTANTIATE_TEST_SUITE_P(
    AllLayouts, KeyboardLayoutTest,
    ::testing::Values(KeyboardLayout::Standard, KeyboardLayout::ETen,
                      KeyboardLayout::Hsu, KeyboardLayout::ETen26,
                      KeyboardLayout::IBM, KeyboardLayout::HanyuPinyin),
    [](const ::testing::TestParamInfo<KeyboardLayout>& info) {
      return std::string(KeyboardLayoutName(info.param));
    });

TEST_F(DirectPunctuationTest, EnteringPinyinRemovesOnlyTheUnfinishedReading) {
  controller->handleKey(Key::asciiKey('s'));
  ASSERT_EQ(ui->lastState.composingBuffer, "ㄋ");
  controller->setKeyboardLayout(KeyboardLayout::HanyuPinyin);
  EXPECT_EQ(ui->lastState.composingBuffer, "");

  controller->setKeyboardLayout(KeyboardLayout::Standard);
  composeChinese();
  controller->handleKey(Key::asciiKey('s'));
  ASSERT_EQ(ui->lastState.composingBuffer, "你ㄋ");
  controller->setKeyboardLayout(KeyboardLayout::HanyuPinyin);
  EXPECT_EQ(ui->lastState.composingBuffer, "你");
  EXPECT_TRUE(ui->committedString.empty());
}

TEST_F(ShiftLetterTest, BridgePreservesShiftForShortcutsAndCandidateSelection) {
  const unsigned shortcutKeys[] = {VK_SPACE, VK_RETURN, VK_TAB,
                                   VK_LEFT,  '1',       VK_OEM_1};
  for (unsigned vk : shortcutKeys) {
    IPC::KeyEventPayload payload{};
    payload.vk = vk;
    payload.ascii = vk == '1' ? '!' : 0;
    payload.shift = true;
    EXPECT_TRUE(mapIpcKey(payload).shiftPressed);
  }
  IPC::KeyEventPayload payload{};
  payload.vk = 'A';
  payload.ascii = 'A';
  payload.shift = true;
  payload.ctrl = true;
  EXPECT_TRUE(mapIpcKey(payload).shiftPressed);
  EXPECT_TRUE(mapIpcKey(payload).ctrlPressed);
}

TEST_F(DirectPunctuationTest, UnknownCtrlEnterSettingCountsAsDisabled) {
  controller->setCtrlEnterKeyBehavior(static_cast<KeyHandlerCtrlEnter>(99));
  composeChinese();
  EXPECT_FALSE(
      controller->handleKey(Key::asciiKey(Key::RETURN, false, /*ctrl=*/true)));
  EXPECT_TRUE(ui->committedString.empty());
}

TEST_F(DirectPunctuationTest, MarkedPhraseReachesTheUserPhraseAdder) {
  composeChinese();
  for (char key : std::string("su3")) {
    ASSERT_TRUE(controller->handleKey(Key::asciiKey(key)));
  }
  const Key markLeft = Key::namedKey(Key::KeyName::LEFT, /*shiftPressed=*/true);
  ASSERT_TRUE(controller->handleKey(markLeft));
  ASSERT_TRUE(controller->handleKey(markLeft));
  ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::RETURN)));
  EXPECT_EQ(phraseAdder->added, "ㄋㄧˇ-ㄋㄧˇ 你你");
}

TEST_F(DirectPunctuationTest, CandidateUsageIsSavedUnderANonAsciiPath) {
  const std::filesystem::path directory =
      std::filesystem::temp_directory_path() / L"mcbopomofo-usage-測試";
  std::filesystem::remove_all(directory);
  std::filesystem::create_directories(directory);
  controller->setCandidateUsagePath(directory / "candidate-usage.txt");
  controller->setCandidateUsageOrderEnabled(true);
  controller->setChooseCandidateUsingSpace(true);
  composeChinese();
  ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::SPACE)));
  controller->selectCandidate(0);
  EXPECT_TRUE(std::filesystem::exists(directory / "candidate-usage.txt"));
  std::filesystem::remove_all(directory);
}

int main(int argc, char** argv) {
  ::testing::InitGoogleTest(&argc, argv);
  return RUN_ALL_TESTS();
}
