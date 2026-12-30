#include <gtest/gtest.h>

#include <filesystem>
#include <fstream>
#include <memory>
#include <string>
#include <vector>

#include "InputController.h"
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

std::string Utf8Path(const std::filesystem::path& path) {
  const auto utf8 = path.u8string();
  return std::string(utf8.begin(), utf8.end());
}

class BugReproTest : public ::testing::Test {
 protected:
  // We don't necessarily need to load a full LM for these state-based bugs,
  // unless it's needed for the converter.
  void SetUp() override {
    std::filesystem::remove_all(root_);
    std::filesystem::create_directories(root_ / "data");
    ui = std::make_unique<MockUI>();
    open();
  }

  void TearDown() override {
    // Windows does not let a mapped file be removed.
    controller.reset();
    data.reset();
    std::filesystem::remove_all(root_);
  }

  // Loads the files as they are now.
  void open() {
    controller.reset();
    data = OpenLanguageData(Utf8Path(root_ / "data"), Utf8Path(root_ / "user"));
    controller =
        std::make_unique<InputController>(data, ui.get(), TestStrings());
    set(&McbSettings::chineseConversion, true);
  }

  template <typename Value>
  void set(Value McbSettings::* setting, Value value) {
    McbSettings settings = controller->settings();
    settings.*setting = value;
    controller->applySettings(settings);
  }

  void write(const std::string& name, const std::string& content) const {
    const std::filesystem::path path = root_ / name;
    std::filesystem::create_directories(path.parent_path());
    std::ofstream(path, std::ios::binary) << content;
  }

  std::vector<std::string> linesOf(const std::string& name) const {
    std::ifstream file(root_ / name);
    std::vector<std::string> lines;
    for (std::string line; std::getline(file, line);) {
      lines.push_back(line);
    }
    return lines;
  }

  bool isEmptyShown() const {
    return ui->lastState.composingBuffer.empty() &&
           ui->lastState.candidates.empty();
  }

  LanguageDataHandle data;
  std::unique_ptr<MockUI> ui;
  std::unique_ptr<InputController> controller;

 private:
  std::filesystem::path root_ =
      std::filesystem::temp_directory_path() / "mcbopomofo-bugrepro";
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
    writeModel();
    reopen();
  }

  void reopen() {
    open();
    set(&McbSettings::spaceChoosesCandidates, false);
  }

  void typeNi() {
    ASSERT_TRUE(controller->handleKey(Key::asciiKey('s', false, false)));
    ASSERT_TRUE(controller->handleKey(Key::asciiKey('u', false, false)));
    ASSERT_TRUE(controller->handleKey(Key::asciiKey('3', false, false)));
  }

  void composeChinese() {
    typeNi();
    ASSERT_EQ(ui->lastState.composingBuffer, "你");
  }

  // Shows the annotation that these databases give a composed syllable.
  void useAnnotator(const std::string& variantRows,
                    const std::string& puaRows) {
    write("data/bpmfvs-variants.txt", kSortedHeader + variantRows);
    write("data/bpmfvs-pua.txt", kSortedHeader + puaRows);
    reopen();
    set(&McbSettings::fontAnnotation, true);
  }

  Key shiftedLetter(char letter) {
    IPC::KeyEventPayload payload{};
    payload.vk = static_cast<unsigned>(letter);
    payload.ascii = static_cast<unsigned>(letter);
    payload.shift = true;
    return mapIpcKey(payload);
  }

 private:
  inline static const std::string kSortedHeader =
      "# format org.openvanilla.mcbopomofo.sorted\n";

  // The rows have to be sorted by key.
  void writeModel() {
    std::string rows = kSortedHeader + "_half_punctuation_< , -1.0\n";
    for (char letter = 'A'; letter <= 'Z'; ++letter) {
      const std::string reading = "_letter_" + std::string(1, letter);
      rows += reading + " " + static_cast<char>(letter + 'a' - 'A') +
              " 0.0\n" + reading + " " + letter + " -1.0\n";
    }
    rows += "_punctuation_< ， -1.0\n"
            "ㄋㄧˇ 你 -1.0\n"
            "ㄋㄧˇ 妳 -2.0\n";
    write("data/data.txt", rows);
  }
};

TEST_F(DirectPunctuationTest,
       StandaloneHalfWidthPunctuationCommitsImmediately) {
  set(&McbSettings::halfWidthPunctuation, true);
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_EQ(ui->committedString, ",");
  EXPECT_TRUE(isEmptyShown());
}

TEST_F(DirectPunctuationTest, RepeatedPunctuationSelectionKeepsComposition) {
  set(&McbSettings::repeatedPunctuationCycles, true);
  EXPECT_TRUE(controller->handleKey(Key::asciiKey('<', false, false)));
  EXPECT_TRUE(ui->committedString.empty());
  EXPECT_EQ(ui->lastState.composingBuffer, "，");
}

TEST_F(DirectPunctuationTest, CandidateSpaceStillPagesCandidates) {
  set(&McbSettings::spaceChoosesCandidates, true);
  composeChinese();
  EXPECT_TRUE(controller->handleKey(Key::asciiKey(Key::SPACE, false, false)));
  EXPECT_TRUE(ui->committedString.empty());
  EXPECT_FALSE(ui->lastState.candidates.empty());
}

const char* LayoutName(McbKeyboardLayout layout) {
  switch (layout) {
    case kMcbLayoutStandard:
      return "Standard";
    case kMcbLayoutETen:
      return "ETen";
    case kMcbLayoutHsu:
      return "Hsu";
    case kMcbLayoutETen26:
      return "ETen26";
    case kMcbLayoutIBM:
      return "IBM";
    case kMcbLayoutHanyuPinyin:
      return "HanyuPinyin";
  }
  return "";
}

class KeyboardLayoutTest
    : public DirectPunctuationTest,
      public ::testing::WithParamInterface<McbKeyboardLayout> {
 protected:
  void SetUp() override {
    DirectPunctuationTest::SetUp();
    set(&McbSettings::layout, GetParam());
  }

  std::string literalDigits() const {
    if (GetParam() == kMcbLayoutStandard ||
        GetParam() == kMcbLayoutIBM) {
      return "";
    }
    return GetParam() == kMcbLayoutETen ? "56" : "0123456789";
  }

  Key digitKey(char digit) {
    IPC::KeyEventPayload payload{};
    payload.vk = digit;
    payload.ascii = static_cast<unsigned>(digit);
    return mapIpcKey(payload);
  }

  static std::string keysForNi(McbKeyboardLayout layout) {
    switch (layout) {
      case kMcbLayoutStandard:
        return "su3";
      case kMcbLayoutETen:
        return "ne3";
      case kMcbLayoutHsu:
        return "nef";
      case kMcbLayoutETen26:
        return "nej";
      case kMcbLayoutIBM:
        return "7a,";
      case kMcbLayoutHanyuPinyin:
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
  set(&McbSettings::composesUppercaseLetters, false);
  for (char letter = 'A'; letter <= 'Z'; ++letter) {
    SCOPED_TRACE(letter);
    ASSERT_TRUE(controller->handleKey(shiftedLetter(letter)));
    EXPECT_EQ(ui->committedString, std::string(1, letter));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
  }
}

TEST_P(KeyboardLayoutTest, LowercaseSettingCommitsAllLettersFromEmptyState) {
  set(&McbSettings::composesUppercaseLetters, true);
  for (char letter = 'A'; letter <= 'Z'; ++letter) {
    SCOPED_TRACE(letter);
    ASSERT_TRUE(controller->handleKey(shiftedLetter(letter)));
    EXPECT_EQ(ui->committedString,
              std::string(1, static_cast<char>(letter + 'a' - 'A')));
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

TEST_P(KeyboardLayoutTest, TopRowDigitsCommitInPlainBopomofoMode) {
  set(&McbSettings::typingMode, kMcbPlainBopomofo);
  for (char digit : literalDigits()) {
    SCOPED_TRACE(digit);
    ASSERT_TRUE(controller->handleKey(digitKey(digit)));
    EXPECT_EQ(ui->committedString, std::string(1, digit));
    EXPECT_TRUE(ui->lastState.composingBuffer.empty());
    EXPECT_TRUE(ui->lastState.candidates.empty());
  }
}

INSTANTIATE_TEST_SUITE_P(
    AllLayouts, KeyboardLayoutTest,
    ::testing::Values(kMcbLayoutStandard, kMcbLayoutETen, kMcbLayoutHsu,
                      kMcbLayoutETen26, kMcbLayoutIBM,
                      kMcbLayoutHanyuPinyin),
    [](const ::testing::TestParamInfo<McbKeyboardLayout>& info) {
      return std::string(LayoutName(info.param));
    });

TEST_F(DirectPunctuationTest, EnteringPinyinRemovesOnlyTheUnfinishedReading) {
  controller->handleKey(Key::asciiKey('s'));
  ASSERT_EQ(ui->lastState.composingBuffer, "ㄋ");
  set(&McbSettings::layout, kMcbLayoutHanyuPinyin);
  EXPECT_EQ(ui->lastState.composingBuffer, "");

  set(&McbSettings::layout, kMcbLayoutStandard);
  composeChinese();
  controller->handleKey(Key::asciiKey('s'));
  ASSERT_EQ(ui->lastState.composingBuffer, "你ㄋ");
  set(&McbSettings::layout, kMcbLayoutHanyuPinyin);
  EXPECT_EQ(ui->lastState.composingBuffer, "你");
  EXPECT_TRUE(ui->committedString.empty());
}

TEST(WindowsKeyBridgeTest, PreservesShiftForShortcutsAndCandidateSelection) {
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

TEST(WindowsKeyBridgeTest, TypedCharactersKeepTheirOrigin) {
  const auto map = [](unsigned vk, char ascii, bool shift) {
    IPC::KeyEventPayload payload{};
    payload.vk = vk;
    payload.ascii = static_cast<unsigned>(ascii);
    payload.shift = shift;
    return mapIpcKey(payload);
  };
  for (char letter = 'A'; letter <= 'Z'; ++letter) {
    SCOPED_TRACE(letter);
    const Key key = map(letter, letter, true);
    EXPECT_EQ(key.ascii, letter);
    EXPECT_FALSE(key.shiftPressed);
    EXPECT_FALSE(key.isFromNumberPad);
  }
  for (char digit = '0'; digit <= '9'; ++digit) {
    SCOPED_TRACE(digit);
    const Key topRow = map(digit, digit, false);
    EXPECT_EQ(topRow.ascii, digit);
    EXPECT_FALSE(topRow.shiftPressed);
    EXPECT_FALSE(topRow.isFromNumberPad);
    const Key numberPad = map(VK_NUMPAD0 + digit - '0', digit, false);
    EXPECT_EQ(numberPad.ascii, digit);
    EXPECT_TRUE(numberPad.isFromNumberPad);
  }
  const Key exclamation = map('1', '!', true);
  EXPECT_EQ(exclamation.ascii, '!');
  EXPECT_TRUE(exclamation.shiftPressed);
  EXPECT_FALSE(exclamation.isFromNumberPad);
}

TEST_F(DirectPunctuationTest, MarkedPhraseReachesTheUserPhrases) {
  composeChinese();
  for (char key : std::string("su3")) {
    ASSERT_TRUE(controller->handleKey(Key::asciiKey(key)));
  }
  const Key markLeft = Key::namedKey(Key::KeyName::LEFT, /*shiftPressed=*/true);
  ASSERT_TRUE(controller->handleKey(markLeft));
  ASSERT_TRUE(controller->handleKey(markLeft));
  ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::RETURN)));
  EXPECT_EQ(linesOf("user/user.txt"),
            (std::vector<std::string>{"# McBopomofo User Phrases",
                                      "你你 ㄋㄧˇ-ㄋㄧˇ"}));
}

TEST_F(DirectPunctuationTest, CandidateUsageIsSavedUnderANonAsciiPath) {
  const std::filesystem::path directory =
      std::filesystem::temp_directory_path() / L"mcbopomofo-usage-測試";
  std::filesystem::remove_all(directory);
  std::filesystem::create_directories(directory);
  controller->setCandidateUsagePath(directory / "candidate-usage.txt");
  set(&McbSettings::ordersByUsage, true);
  set(&McbSettings::spaceChoosesCandidates, true);
  composeChinese();
  ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::SPACE)));
  controller->selectCandidate(0);
  EXPECT_TRUE(std::filesystem::exists(directory / "candidate-usage.txt"));
  std::filesystem::remove_all(directory);
}

TEST_F(DirectPunctuationTest, UserPhraseWinsAndExcludedPhraseIsNotOffered) {
  write("user/user.txt", "妮 ㄋㄧˇ\n");
  write("user/exclude.txt", "妳 ㄋㄧˇ\n");
  reopen();
  set(&McbSettings::spaceChoosesCandidates, true);
  typeNi();
  EXPECT_EQ(ui->lastState.composingBuffer, "妮");
  ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::SPACE)));
  EXPECT_EQ(ui->lastState.candidates, (std::vector<std::string>{"妮", "你"}));
}

TEST_F(DirectPunctuationTest, LoadedPhraseReplacementApplies) {
  write("user/phrases-replacement.txt", "你 妮\n");
  mcb_language_data_reload_user_files(data.get());
  typeNi();
  EXPECT_EQ(ui->lastState.composingBuffer, "妮");
}

TEST_F(DirectPunctuationTest, ExternalConverterConvertsTheCommittedText) {
  const auto exclaim = [](void*, McbUtf8Slice text, McbTextReceiver output) {
    const std::string converted = ToString(text) + "!";
    output.receive(output.context, ToSlice(converted));
  };
  mcb_language_data_set_converter(data.get(), {exclaim, nullptr});
  typeNi();
  ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::RETURN)));
  EXPECT_EQ(ui->committedString, "你!");
}

// UTF-8 for U+E01E0, U+E01E1 and U+F145.
const std::string kUnannotatedSelector = "\xF3\xA0\x87\xA0";
const std::string kReadingSelector = "\xF3\xA0\x87\xA1";
const std::string kPuaGlyph = "\xEF\x85\x85";

TEST_F(DirectPunctuationTest, AnnotationUsesTheVariantOfTheReading) {
  useAnnotator("你-na 你" + kUnannotatedSelector + "\n" + "你-ㄋㄧˇ 你" +
                   kReadingSelector + "\n",
               "");
  typeNi();
  ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::RETURN)));
  EXPECT_EQ(ui->committedString, "你" + kReadingSelector);
}

TEST_F(DirectPunctuationTest, AnnotationAddsThePuaGlyphOfAMissingVariant) {
  useAnnotator("你-na 你" + kUnannotatedSelector + "\n",
               "ㄋㄧˇ " + kPuaGlyph + "\n");
  typeNi();
  ASSERT_TRUE(controller->handleKey(Key::asciiKey(Key::RETURN)));
  EXPECT_EQ(ui->committedString, "你" + kUnannotatedSelector + kPuaGlyph);
}

int main(int argc, char** argv) {
  ::testing::InitGoogleTest(&argc, argv);
  return RUN_ALL_TESTS();
}
