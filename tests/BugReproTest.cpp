#include <gtest/gtest.h>

#include <memory>

#include "InputController.h"
#include "KeyHandler.h"
#include "LanguageModelLoader.h"
#include "McBopomofoLM.h"
#include "ParselessPhraseDB.h"
#include "PathCompat.h"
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

class DummyLocalizedStrings : public LocalizedStrings {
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
                                           const std::string& s) override {
    return s;
  }
  std::string markingNotAvailableInFontAnnotationMode() override { return ""; }
};

class DummyInputControllerLocalizedStrings
    : public InputController::LocalizedStrings {
 public:
  std::string boost() override { return "Boost"; }
  std::string exclude() override { return "Exclude"; }
  std::string cancel() override { return "Cancel"; }
  std::string boostPrompt() override { return "Boost?"; }
  std::string excludePrompt() override { return "Exclude?"; }
};

class DummyUserPhraseAdder : public UserPhraseAdder {
 public:
  void addUserPhrase(const std::string_view&,
                     const std::string_view&) override {}
  void removeUserPhrase(const std::string_view&,
                        const std::string_view&) override {}
};

class BugReproTest : public ::testing::Test {
 protected:
  void SetUp() override {
    lm = std::make_shared<McBopomofoLM>();
    // We don't necessarily need to load a full LM for these state-based bugs,
    // unless it's needed for the converter.

    keyHandler = std::make_shared<KeyHandler>(
        lm, nullptr, std::make_shared<DummyUserPhraseAdder>(),
        std::make_unique<DummyLocalizedStrings>());
    ui = std::make_unique<MockUI>();
    controller = std::make_unique<InputController>(
        keyHandler, ui.get(),
        std::make_unique<DummyInputControllerLocalizedStrings>());
    keyHandler->setChineseConversionEnabled(true);
  }

  std::shared_ptr<McBopomofoLM> lm;
  std::shared_ptr<KeyHandler> keyHandler;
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

TEST_F(BugReproTest, ResetDuringNumberInputCommitsNothing) {
  controller->handleKey(Key::asciiKey('\\', false, true));
  controller->selectCandidate(2);
  controller->handleKey(Key::asciiKey('1', false, false));
  ASSERT_EQ(ui->lastState.composingBuffer, "[數字] 1");

  controller->reset();
  EXPECT_EQ(ui->committedString, "");
  EXPECT_EQ(ui->lastState.composingBuffer, "");
}

TEST_F(BugReproTest, ResetDuringIcuTransformInputCommitsNothing) {
  controller->handleKey(Key::asciiKey('\\', false, true));
  controller->selectCandidate(3);
  controller->handleKey(Key::asciiKey('a', false, false));

  controller->reset();
  EXPECT_EQ(ui->committedString, "");
  EXPECT_EQ(ui->lastState.composingBuffer, "");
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
  // In InputController, Empty state results in ui->Reset() and currentState_
  // being Empty. In our MockUI, we check resetCalled.
  EXPECT_TRUE(ui->resetCalled);
  EXPECT_NE(dynamic_cast<InputStates::Empty*>(controller->currentState()),
            nullptr);
}

TEST_F(BugReproTest, BackspaceInSelectingFeatureReturnsToEmpty) {
  ui->resetCalled = false;  // Reset for this test
  controller->handleKey(Key::asciiKey('\\', false, true));
  ASSERT_EQ(ui->lastState.candidates[0], "Big5 輸入");

  controller->handleKey(Key::asciiKey(Key::BACKSPACE, false, false));

  EXPECT_TRUE(ui->resetCalled);
  EXPECT_NE(dynamic_cast<InputStates::Empty*>(controller->currentState()),
            nullptr);
}

TEST_F(BugReproTest, AutoTriggeredAssociatedPhrasesTabExpandsCandidateList) {
  controller->setStateForTesting(
      std::make_unique<InputStates::AssociatedPhrases>(
          std::make_unique<InputStates::Inputting>("", 0), 0, "ㄇㄧㄥˊ", "名",
          0,
          std::vector<InputStates::ChoosingCandidate::Candidate>{
              {"ㄇㄧㄥˊ-ㄗˋ", "名字", "名字"}, {"ㄇㄧㄥˊ-ㄘˊ", "名詞", "名詞"}},
          true),
      0);

  EXPECT_TRUE(controller->handleKey(Key::asciiKey(Key::TAB, false, false)));

  auto* associated =
      dynamic_cast<InputStates::AssociatedPhrases*>(controller->currentState());
  ASSERT_NE(associated, nullptr);
  EXPECT_FALSE(associated->autoTriggered);
  ASSERT_EQ(associated->candidates.size(), 2u);
  EXPECT_EQ(associated->candidates[0].value, "名字");
  EXPECT_EQ(associated->candidates[1].value, "名詞");
}

TEST_F(BugReproTest, AssociatedPhrasesCancelRestoresChoosingCandidateState) {
  std::vector<InputStates::ChoosingCandidate::Candidate> baseCandidates{
      {"ㄇㄧㄥˊ", "名", "名"},
      {"ㄇㄧㄥˊ", "明", "明"},
  };
  std::vector<InputStates::ChoosingCandidate::Candidate> associatedCandidates{
      {"ㄇㄧㄥˊ-ㄘˊ", "名詞", "名詞"},
  };

  controller->setStateForTesting(
      std::make_unique<InputStates::AssociatedPhrases>(
          std::make_unique<InputStates::ChoosingCandidate>("名", 1, 0,
                                                           baseCandidates),
          0, "ㄇㄧㄥˊ", "名", 0, associatedCandidates, false),
      0);

  EXPECT_TRUE(controller->handleKey(Key::asciiKey(Key::ESC, false, false)));

  auto* choosing =
      dynamic_cast<InputStates::ChoosingCandidate*>(controller->currentState());
  ASSERT_NE(choosing, nullptr);
  ASSERT_EQ(choosing->candidates.size(), 2u);
  EXPECT_EQ(choosing->candidates[0].value, "名");
  EXPECT_EQ(choosing->candidates[1].value, "明");
}

TEST_F(BugReproTest,
       SelectionActionJKMovesCandidateCursorInsteadOfSelectingCandidate) {
  std::vector<InputStates::ChoosingCandidate::Candidate> candidates{
      {"ㄇㄧㄥˊ", "名", "名"},
      {"ㄇㄧㄥˊ", "明", "明"},
      {"ㄇㄧㄥˊ", "銘", "銘"},
  };

  controller->setCandidateKeys("asdfghjkl");
  controller->setSelectionAction("JK");
  controller->setStateForTesting(
      std::make_unique<InputStates::ChoosingCandidate>("名", 1, 0, candidates),
      1);

  EXPECT_TRUE(controller->handleKey(Key::asciiKey('j', false, false)));
  EXPECT_NE(
      dynamic_cast<InputStates::ChoosingCandidate*>(controller->currentState()),
      nullptr);
  EXPECT_EQ(controller->candidateIndex(), 0);
  EXPECT_TRUE(ui->committedString.empty());

  EXPECT_TRUE(controller->handleKey(Key::asciiKey('k', false, false)));
  EXPECT_NE(
      dynamic_cast<InputStates::ChoosingCandidate*>(controller->currentState()),
      nullptr);
  EXPECT_EQ(controller->candidateIndex(), 1);
  EXPECT_TRUE(ui->committedString.empty());
}

TEST_F(BugReproTest,
       SelectionActionHLMovesCandidateCursorInsteadOfSelectingCandidate) {
  std::vector<InputStates::ChoosingCandidate::Candidate> candidates{
      {"ㄇㄧㄥˊ", "名", "名"},
      {"ㄇㄧㄥˊ", "明", "明"},
      {"ㄇㄧㄥˊ", "銘", "銘"},
  };

  controller->setCandidateKeys("asdfghjkl");
  controller->setSelectionAction("HL");
  controller->setStateForTesting(
      std::make_unique<InputStates::ChoosingCandidate>("名", 1, 0, candidates),
      1);

  EXPECT_TRUE(controller->handleKey(Key::asciiKey('h', false, false)));
  EXPECT_NE(
      dynamic_cast<InputStates::ChoosingCandidate*>(controller->currentState()),
      nullptr);
  EXPECT_EQ(controller->candidateIndex(), 0);
  EXPECT_TRUE(ui->committedString.empty());

  EXPECT_TRUE(controller->handleKey(Key::asciiKey('l', false, false)));
  EXPECT_NE(
      dynamic_cast<InputStates::ChoosingCandidate*>(controller->currentState()),
      nullptr);
  EXPECT_EQ(controller->candidateIndex(), 1);
  EXPECT_TRUE(ui->committedString.empty());
}

TEST_F(BugReproTest, PunctuationWithoutAssociatedPhrasesDoesNotTriggerError) {
  constexpr char kPunctuationOnlyLm[] = R"(
# format org.openvanilla.mcbopomofo.sorted
_punctuation_, ， -1.0
)";

  lm->loadLanguageModel(std::make_unique<ParselessPhraseDB>(
      kPunctuationOnlyLm, sizeof(kPunctuationOnlyLm)));
  keyHandler->setAssociatedPhrasesEnabled(true);

  InputStates::Empty state;
  int errorCount = 0;
  int stateCount = 0;

  EXPECT_TRUE(keyHandler->handle(
      Key::asciiKey(',', false, false), &state,
      [&stateCount](std::unique_ptr<InputState>) { stateCount++; },
      [&errorCount]() { errorCount++; }));

  EXPECT_EQ(errorCount, 0);
  EXPECT_GE(stateCount, 1);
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
_punctuation_list 　 -1.0
ㄋㄧ 你 -1.0
ㄋㄧˇ 你 -1.0
ㄋㄧˇ-ㄏㄠˇ 你好 -1.0
ㄋㄧˇ-ㄏㄠˇ 妳好 -2.0
ㄏㄠˇ 好 -1.0
)";
    lm->loadLanguageModel(
        std::make_unique<ParselessPhraseDB>(model, sizeof(model)));
    controller->setChooseCandidateUsingSpace(false);
  }

  void composeChinese() {
    ASSERT_TRUE(controller->handleKey(Key::asciiKey('s', false, false)));
    ASSERT_TRUE(controller->handleKey(Key::asciiKey('u', false, false)));
    ASSERT_TRUE(controller->handleKey(Key::asciiKey('3', false, false)));
    ASSERT_EQ(ui->lastState.composingBuffer, "你");
  }
};

TEST_F(DirectPunctuationTest, StandaloneFullWidthPunctuationCommitsImmediately) {
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_EQ(ui->committedString, "，");
  EXPECT_NE(dynamic_cast<InputStates::Empty*>(controller->currentState()), nullptr);
}

TEST_F(DirectPunctuationTest, StandaloneHalfWidthPunctuationCommitsImmediately) {
  controller->setHalfWidthPunctuationEnabled(true);
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_EQ(ui->committedString, ",");
  EXPECT_NE(dynamic_cast<InputStates::Empty*>(controller->currentState()), nullptr);
}

TEST_F(DirectPunctuationTest, PunctuationCommitsPendingChineseTogether) {
  composeChinese();
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_EQ(ui->committedString, "你，");
  EXPECT_NE(dynamic_cast<InputStates::Empty*>(controller->currentState()), nullptr);
}

TEST_F(DirectPunctuationTest, ResetInPunctuationListCommitsOnlyTheText) {
  composeChinese();
  ASSERT_TRUE(controller->handleKey(Key::asciiKey('`', false, false)));
  ASSERT_EQ(ui->lastState.composingBuffer, "你　");

  controller->reset();
  EXPECT_EQ(ui->committedString, "你");
  EXPECT_EQ(ui->lastState.composingBuffer, "");
}

TEST_F(DirectPunctuationTest, ResetInPunctuationListAloneCommitsNothing) {
  ASSERT_TRUE(controller->handleKey(Key::asciiKey('`', false, false)));

  controller->reset();
  EXPECT_EQ(ui->committedString, "");
  EXPECT_EQ(ui->lastState.composingBuffer, "");
}

TEST_F(DirectPunctuationTest, SecondBacktickCommitsTheTextAndOpensFeatures) {
  composeChinese();
  controller->handleKey(Key::asciiKey('`', false, false));
  ASSERT_TRUE(controller->handleKey(Key::asciiKey('`', false, false)));

  EXPECT_EQ(ui->committedString, "你");
  EXPECT_EQ(ui->lastState.composingBuffer, "");
  ASSERT_FALSE(ui->lastState.candidates.empty());
  EXPECT_EQ(ui->lastState.candidates[0], "Big5 輸入");

  controller->handleKey(Key::asciiKey(Key::ESC, false, false));
  composeChinese();
}

TEST_F(DirectPunctuationTest, BoostMenuStartsOnBoost) {
  composeChinese();
  for (char key : {'c', 'l', '3'}) {
    controller->handleKey(Key::asciiKey(key, false, false));
  }
  controller->handleKey(Key::namedKey(Key::KeyName::DOWN, false, false));
  controller->handleKey(Key::namedKey(Key::KeyName::RIGHT, false, false));
  ASSERT_EQ(controller->candidateIndex(), 1);
  ASSERT_EQ(ui->lastState.candidates[1], "妳好");
  controller->handleKey(Key::asciiKey('+', false, false));

  ASSERT_EQ(ui->lastState.candidates[0], "Boost");
  EXPECT_EQ(ui->lastState.candidateIndex, 0);
}

TEST_F(DirectPunctuationTest, SpaceCommitsPendingChineseTogether) {
  composeChinese();
  EXPECT_TRUE(controller->handleKey(Key::asciiKey(Key::SPACE, false, false)));
  EXPECT_EQ(ui->committedString, "你 ");
  EXPECT_NE(dynamic_cast<InputStates::Empty*>(controller->currentState()), nullptr);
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
  controller->setKeyboardLayout(
      Formosa::Mandarin::BopomofoKeyboardLayout::HsuLayout());
  EXPECT_TRUE(controller->handleKey(Key::asciiKey(',', false, false)));
  EXPECT_EQ(ui->committedString, "，");
}

TEST_F(DirectPunctuationTest, UnchangedHsuHalfWidthPunctuationPassesToHost) {
  controller->setKeyboardLayout(
      Formosa::Mandarin::BopomofoKeyboardLayout::HsuLayout());
  controller->setHalfWidthPunctuationEnabled(true);
  EXPECT_FALSE(controller->handleKey(Key::asciiKey(',', false, false)));
  EXPECT_TRUE(ui->committedString.empty());
  EXPECT_NE(dynamic_cast<InputStates::Empty*>(controller->currentState()), nullptr);
}

TEST_F(DirectPunctuationTest, HalfWidthPunctuationCommitsPendingChineseTogether) {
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
        data += reading + " " + static_cast<char>(letter + 'a' - 'A') + " 0.0\n";
        data += reading + " " + letter + " -1.0\n";
      }
      for (char digit = '0'; digit <= '9'; ++digit) {
        data += "_numpad_" + std::string(1, digit) + " " + digit + " 0.0\n";
      }
      return data + "_punctuation_! ！ -1.0\nㄋㄧ 你 -1.0\nㄋㄧˇ 你 -1.0\n";
    }();
    lm->loadLanguageModel(
        std::make_unique<ParselessPhraseDB>(model.data(), model.size()));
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
      public ::testing::WithParamInterface<
          const Formosa::Mandarin::BopomofoKeyboardLayout*> {
 protected:
  void SetUp() override {
    ShiftLetterTest::SetUp();
    controller->setKeyboardLayout(GetParam());
  }

  std::string literalDigits() const {
    using Formosa::Mandarin::BopomofoKeyboardLayout;
    if (GetParam() == BopomofoKeyboardLayout::StandardLayout() ||
        GetParam() == BopomofoKeyboardLayout::IBMLayout()) {
      return "";
    }
    return GetParam() == BopomofoKeyboardLayout::ETenLayout()
               ? "56"
               : "0123456789";
  }

  Key digitKey(char digit, bool numberPad = false) {
    IPC::KeyEventPayload payload{};
    payload.vk = numberPad ? VK_NUMPAD0 + digit - '0' : digit;
    payload.ascii = static_cast<unsigned>(digit);
    return mapIpcKey(payload);
  }

  void composeChineseForLayout() {
    using Formosa::Mandarin::BopomofoKeyboardLayout;
    using Formosa::Mandarin::BopomofoSyllable;
    const std::string keys =
        GetParam() == BopomofoKeyboardLayout::HanyuPinyinLayout()
            ? "ni3"
            : GetParam()->keySequenceFromSyllable(
                  BopomofoSyllable::FromComposedString("ㄋㄧˇ"));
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

TEST_P(KeyboardLayoutTest, UppercaseSettingCommitsPendingChineseWithAllLetters) {
  controller->setPutLowercaseLettersToComposingBuffer(false);
  for (char letter = 'A'; letter <= 'Z'; ++letter) {
    SCOPED_TRACE(letter);
    ASSERT_NO_FATAL_FAILURE(composeChineseForLayout());
    ASSERT_TRUE(controller->handleKey(shiftedLetter(letter)));
    EXPECT_EQ(ui->committedString, "你" + std::string(1, letter));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
  }
}

TEST_P(KeyboardLayoutTest, LowercaseSettingCommitsPendingChineseWithAllLetters) {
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
  lm->loadLanguageModel(
      std::make_unique<ParselessPhraseDB>(model, sizeof(model)));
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
    EXPECT_EQ(unigrams[0].value(), literal);
  }
  EXPECT_TRUE(lm->hasUnigrams(" "));
  ASSERT_EQ(lm->getUnigrams(" ").size(), 1u);
  EXPECT_EQ(lm->getUnigrams(" ")[0].value(), " ");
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
  controller->setKeyboardLayout(
      Formosa::Mandarin::BopomofoKeyboardLayout::HsuLayout());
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
    ::testing::Values(
        Formosa::Mandarin::BopomofoKeyboardLayout::StandardLayout(),
        Formosa::Mandarin::BopomofoKeyboardLayout::ETenLayout(),
        Formosa::Mandarin::BopomofoKeyboardLayout::HsuLayout(),
        Formosa::Mandarin::BopomofoKeyboardLayout::ETen26Layout(),
        Formosa::Mandarin::BopomofoKeyboardLayout::IBMLayout(),
        Formosa::Mandarin::BopomofoKeyboardLayout::HanyuPinyinLayout()),
    [](const ::testing::TestParamInfo<
        const Formosa::Mandarin::BopomofoKeyboardLayout*>& info) {
      return info.param->name();
    });

TEST_F(ShiftLetterTest, BridgePreservesShiftForShortcutsAndCandidateSelection) {
  const unsigned shortcutKeys[] = {VK_SPACE, VK_RETURN, VK_TAB,
                                   VK_LEFT, '1', VK_OEM_1};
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


// Upstream 7f7ae3a expected these digits to pass through when the buffer is
// empty. This fork commits unassigned top-row digits itself (see
// TopRowDigitsCommitFromEmptyState), including when pending Chinese exists, so
// the digit is consumed exactly once and never reaches the error path.
TEST_F(BugReproTest, NumberRowCommitsForLayoutsWithoutNumberKeys) {
  const Formosa::Mandarin::BopomofoKeyboardLayout* layouts[] = {
      Formosa::Mandarin::BopomofoKeyboardLayout::HsuLayout(),
      Formosa::Mandarin::BopomofoKeyboardLayout::ETen26Layout(),
  };

  for (const auto* layout : layouts) {
    keyHandler->setKeyboardLayout(layout);

    for (char digit = '0'; digit <= '9'; ++digit) {
      InputStates::Inputting state("", 0);
      int errorCount = 0;
      int stateCount = 0;

      EXPECT_TRUE(keyHandler->handle(
          Key::asciiKey(digit), &state,
          [&stateCount](std::unique_ptr<InputState>) { stateCount++; },
          [&errorCount]() { errorCount++; }));
      EXPECT_EQ(errorCount, 0);
      EXPECT_EQ(stateCount, 1);
    }
  }
}

TEST(PathTest, Utf8PathsKeepCharactersOutsideTheCodePage) {
  // A Chinese name and an emoji, which no ANSI code page has together.
  const std::string utf8 =
      "C:\\\xE7\x8E\x8B\xE5\xB0\x8F\xE6\x98\x8E\xF0\x9F\x98\x80";
  EXPECT_EQ(fcitx5_compat::pathFromUtf8(utf8).wstring(),
            L"C:\\\u738B\u5C0F\u660E\U0001F600");
}

int main(int argc, char** argv) {
  ::testing::InitGoogleTest(&argc, argv);
  return RUN_ALL_TESTS();
}
