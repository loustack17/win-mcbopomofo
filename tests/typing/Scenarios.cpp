#include "Scenarios.h"

#include <algorithm>
#include <cstdio>

#include "InputMethod.h"
#include "Keyboard.h"

namespace typing_test {

namespace {

// Types into one editor of a new window.
using Body = std::function<void(Editor&)>;

struct Typing {
  const char* name;
  Body body;
  const char* settings = "";
};

Body Commits(const char* keys, const wchar_t* expected) {
  return [=](Editor& editor) {
    editor.Type(keys);
    editor.Expect(expected);
  };
}

// The composition is checked before the key that commits it.
Body ComposesThenCommits(const char* keys, const wchar_t* expected) {
  return [=](Editor& editor) {
    editor.Type(keys);
    editor.ExpectComposing(expected);
    editor.Type("{Enter}");
    editor.Expect(expected);
  };
}

void AddsMarkedPhrase(Editor& editor) {
  editor.Type("su3{Down}2al ");
  editor.ExpectComposing(L"妳貓");
  editor.Type("{S-Left}{S-Left}{Enter}{Enter}");
  editor.Expect(L"妳貓");
  RestartServer();
  editor.Type("su3al {Enter}");
  editor.Expect(L"妳貓妳貓", "added phrase");
}

void BoostsCandidate(Editor& editor) {
  editor.Type("su3cl3{Down}{Right}+{Enter}{Enter}");
  editor.Expect(L"你好");
  editor.Type("su3cl3{Enter}");
  editor.Expect(L"你好妳好", "boosted phrase");
}

void ExcludesCandidate(Editor& editor) {
  editor.Type("su3cl3{Down}-{Enter}{Enter}");
  editor.Expect(L"你好");
  editor.Type("su3cl3{Down}1{Enter}");
  editor.Expect(L"你好妳好", "first candidate without the excluded one");
}

void TogglesEnglish(Editor& editor) {
  editor.Type("su3cl3{Enter}{Shift}abc 123{Shift}su3cl3{Enter}");
  editor.Expect(L"你好abc 123你好");
}

void TogglesWhileComposing(Editor& editor) {
  editor.Type("su3cl3{Shift}");
  editor.Expect(L"你好", "text after the toggle");
  editor.Type("ok{Shift}cl3{Enter}");
  editor.Expect(L"你好ok好");
}

void KeepsClipboardWhileComposing(Editor& editor) {
  SetClipboardText(L"clip");
  editor.Type("su3cl3{C-c}{C-v}{Enter}");
  editor.Expect(L"你好");
  if (ClipboardText() != L"clip") {
    throw Failure("clipboard: expected 'clip', actual '" +
                  Utf8(ClipboardText()) + "'");
  }
}

void ExpectFromServer(const std::string& actual, const std::string& expected,
                      const char* what) {
  if (actual != expected) {
    throw Failure(std::string(what) + ": expected '" + expected +
                  "', actual '" + actual + "'");
  }
}

// Programs share one server, which must keep what each of them composes apart.
void KeepsTextWhenAnotherProgramResets(Editor& editor) {
  editor.Type("su3cl");
  const std::string handedOver = ResetAsAnotherProgram().commitString;
  editor.Type("3{Enter}");
  editor.Expect(L"你好");
  ExpectFromServer(handedOver, "", "text handed to the other program");
}

void KeepsTextWhenAnotherProgramTypes(Editor& editor) {
  editor.Type("su3cl3");
  editor.ExpectComposing(L"你好");
  const auto reply = TypeAsAnotherProgram('j');
  ExpectFromServer(reply.commitString, "", "text committed to the other");
  ExpectFromServer(reply.composingBuffer, "ㄨ", "composition of the other");
  editor.Type("su3{Enter}");
  editor.Expect(L"你好你");
  ExpectFromServer(ResetAsAnotherProgram().commitString, "ㄨ",
                   "text kept for the other program");
}

// The server declines the key and hands back what was composed, which the key
// must follow.
void KeepsOrderOfDeclinedKeyAfterAnotherProgramTypes(Editor& editor) {
  editor.Type("su3cl3");
  editor.ExpectComposing(L"你好");
  TypeAsAnotherProgram('j');
  editor.Type("!");
  editor.Expect(L"你好!");
}

void IgnoresSelectionOfAnotherProgram(Editor& editor) {
  editor.Type("su3{Down}");
  const auto reply = SelectAsAnotherProgram(1);
  ExpectFromServer(reply.commitString, "", "text committed to the other");
  if (!reply.candidates.empty()) {
    throw Failure("the other program got the candidates");
  }
  editor.Type("1{Enter}");
  editor.Expect(L"你");
}

void KeepsFastTyping(Editor& editor) {
  constexpr const char* kWords[] = {
      "su3cl3",  "ji3ap6",  "rup wu0 ", "wu0 fu4",  "cp3cl3",   "vu,4vu,4",
      "q/6u.3",  "vm,6g/ ", "xl3g ",    "2u04sl3",  "5j/ eji6", "w96j0 ",
      "vu3cj0 ", "dj94xk4", "g6ru0 ",   "ej/ yji4", "au/6y4",   "yl30 ",
      "y94ru04", "jp4wu6",  "g4ru,4",   "dk3u3",    "5 2l4",
  };
  std::string keys;
  for (const char* word : kWords) keys += std::string(word) + "{Enter}";
  TypeAtOnce(keys);
  editor.Expect(
      L"你好我們今天天氣很好謝謝朋友學生老師電腦中國台灣喜歡快樂時間工作名字"
      L"早安再見問題世界可以知道");
}

// Programs share one server, so keys meet the requests of other programs.
void KeepsFastTypingWhileTheServerIsBusy(Editor& editor) {
  const ServerTraffic traffic;
  KeepsFastTyping(editor);
}

void KeepsFastPunctuation(Editor& editor) {
  TypeAtOnce("su3cl3<ji3ap6>");
  editor.Expect(L"你好，我們。");
}

std::vector<Typing> TypingScenarios() {
  return {
      {"compose and commit", ComposesThenCommits("su3cl3", L"你好")},
      {"number key chooses", ComposesThenCommits("su3cl3 2", L"妳好")},
      {"Space turns the page", ComposesThenCommits("su3  3", L"聻")},
      {"PageDown turns the page",
       ComposesThenCommits("su3{Down}{PageDown}1", L"祢")},
      {"arrows and Enter choose",
       ComposesThenCommits("su3{Down}{Right}{Right}{Right}{Left}{Enter}",
                           L"擬")},
      // ㄧˋ has more candidates than any other syllable.
      {"longest candidate list", ComposesThenCommits("u4 2", L"議")},
      {"mark and add a phrase", AddsMarkedPhrase},
      {"boost a candidate", BoostsCandidate},
      {"exclude a candidate", ExcludesCandidate},
      {"punctuation commits at the end",
       Commits("su3cl3<>?!:", L"你好，。？！：")},
      {"Ctrl punctuation", Commits("{C-,}{C-.}", L"，。")},
      {"punctuation list", ComposesThenCommits("su3`4", L"你。")},
      {"two backticks open the features", Commits("su3``1a4a4", L"你中")},
      {"number input", Commits("{C-\\}312{S-2}", L"壹拾貳")},
      {"Backspace", ComposesThenCommits("su3cl3{Bs}", L"你")},
      {"Backspace in a reading", ComposesThenCommits("su{Bs}u3", L"你")},
      {"Delete", ComposesThenCommits("su3cl3{Left}{Del}", L"你")},
      {"insert in the middle",
       ComposesThenCommits("su3cl3{Left}ap6", L"你們好")},
      {"Left and Right",
       ComposesThenCommits("su3cl3{Left}{Left}{Right}{Bs}", L"好")},
      {"Home and End",
       ComposesThenCommits("su3cl3{Home}{Del}{End}su3", L"好你")},
      {"Esc clears the reading", ComposesThenCommits("su3cl{Esc}", L"你")},
      {"Esc closes the candidates",
       ComposesThenCommits("su3cl3{Down}{Esc}", L"你好")},
      {"Tab cycles", ComposesThenCommits("su3{Tab}{Tab}{S-Tab}", L"妳")},
      {"Shift+Enter offers phrases",
       ComposesThenCommits("su3{S-Enter}2", L"你的")},
      {"associated phrase hint", ComposesThenCommits("su3{S-Enter}", L"你們"),
       "AssociatedPhrasesEnabled=1\n"},
      {"Tab expands the hint", ComposesThenCommits("su3{Tab}2", L"你的"),
       "AssociatedPhrasesEnabled=1\n"},
      {"Shift toggles English", TogglesEnglish},
      {"Shift toggles while composing", TogglesWhileComposing},
      {"uppercase letters", Commits("su3AB", L"你AB")},
      {"number pad while composing", ComposesThenCommits("su3{Num5}", L"你5")},
      {"number pad with nothing composed", Commits("{Num4}", L"4")},
      {"half-width punctuation with nothing composed", Commits("!?", L"!?"),
       "HalfWidthPunctuationEnabled=1\n"},
      {"copy and paste",
       Commits("su3cl3{Enter}{S-Home}{C-c}{End}{C-v}", L"你好你好")},
      {"copy and paste while composing", KeepsClipboardWhileComposing},
      {"another program resets mid-syllable",
       KeepsTextWhenAnotherProgramResets},
      {"another program types mid-composition",
       KeepsTextWhenAnotherProgramTypes},
      {"declined key after another program typed",
       KeepsOrderOfDeclinedKeyAfterAnotherProgramTypes,
       "HalfWidthPunctuationEnabled=1\n"},
      {"another program selects mid-choice", IgnoresSelectionOfAnotherProgram},
      {"fast typing", KeepsFastTyping},
      {"fast typing while the server is busy",
       KeepsFastTypingWhileTheServerIsBusy},
      {"fast typing with punctuation", KeepsFastPunctuation},
  };
}

struct Interruption {
  const char* name;
  const char* keys;
  // What the composition leaves in the first editor.
  const wchar_t* left;
};

constexpr Interruption kInterruptions[] = {
    {"composing", "su3cl3", L"你好"},
    {"punctuation list", "su3`", L"你"},
    {"number input", "{C-\\}312", L""},
};

// Typing elsewhere must start afresh, which also shows that the first editor
// has been dealt with.
void LeaveFor(Editor& first, Editor& other, const Interruption& interruption) {
  first.Type(interruption.keys);
  other.Focus();
  other.Type("cl3{Enter}");
  other.Expect(L"好", "text of the editor that got the focus");
  first.Expect(interruption.left, "text of the editor that lost the focus");
}

// Typing in the same editor must start afresh after what was left there.
void EndAsHost(Editor& editor, const Interruption& interruption) {
  editor.Type(interruption.keys);
  // Editor::Focus has made the edit control the focus of this thread.
  EndCompositionAsHost(GetFocus());
  editor.Expect(interruption.left, "text the ended composition left");
  editor.Type("cl3{Enter}");
  editor.Expect(std::wstring(interruption.left) + L"好",
                "text typed afterwards");
}

struct ControlClass {
  const char* name;
  const wchar_t* windowClass;
};

constexpr ControlClass kControls[] = {{"EDIT", L"EDIT"},
                                      {"RICHEDIT50W", L"RICHEDIT50W"}};

std::wstring SystemProgram(const wchar_t* directory, const wchar_t* name) {
  wchar_t windows[MAX_PATH] = {};
  GetWindowsDirectoryW(windows, MAX_PATH);
  return std::wstring(windows) + L"\\" + directory + L"\\" + name;
}

void AddEditorScenario(std::vector<Scenario>& scenarios,
                       const std::string& prefix, const wchar_t* windowClass,
                       const Typing& typing) {
  scenarios.push_back({prefix + typing.name, [windowClass, typing] {
                         ResetInputMethod(typing.settings);
                         Window window(windowClass);
                         const auto editor = window.AddEditor();
                         editor->Focus();
                         typing.body(*editor);
                       }});
}

void AddControlScenarios(std::vector<Scenario>& scenarios,
                         const ControlClass& control) {
  const std::string prefix = std::string("[") + control.name + "] ";
  const wchar_t* windowClass = control.windowClass;
  for (const Typing& typing : TypingScenarios()) {
    AddEditorScenario(scenarios, prefix, windowClass, typing);
  }
  for (const Interruption& interruption : kInterruptions) {
    const std::string leaving = prefix + "leave " + interruption.name + " for ";
    scenarios.push_back(
        {leaving + "another control", [windowClass, interruption] {
           ResetInputMethod();
           Window window(windowClass);
           const auto first = window.AddEditor();
           const auto second = window.AddEditor();
           first->Focus();
           LeaveFor(*first, *second, interruption);
         }});
    scenarios.push_back(
        {leaving + "another program", [windowClass, interruption] {
           ResetInputMethod();
           Window window(windowClass);
           const auto first = window.AddEditor();
           const auto notepad =
               OpenNotepad(SystemProgram(L"System32", L"notepad.exe"));
           first->Focus();
           LeaveFor(*first, *notepad, interruption);
         }});
    scenarios.push_back({prefix + "host ends " + interruption.name,
                         [windowClass, interruption] {
                           ResetInputMethod();
                           Window window(windowClass);
                           const auto editor = window.AddEditor();
                           editor->Focus();
                           EndAsHost(*editor, interruption);
                         }});
  }
}

constexpr UINT kToggleHalfWidthPunctuationItem = 102;
constexpr UINT kToggleChineseConversionItem = 103;

void ExpectLabel(LanguageBarButton& button, std::wstring_view expected,
                 std::chrono::milliseconds timeout = kPatience) {
  std::wstring actual;
  if (!WaitUntil([&] { return (actual = button.Label()) == expected; },
                 timeout)) {
    throw Failure("label: expected '" + Utf8(expected) + "', actual '" +
                  Utf8(actual) + "'");
  }
}

void ExpectSettingsLine(std::string_view expected) {
  Require(
      [expected] {
        const auto lines = SettingsFileLines();
        return std::find(lines.begin(), lines.end(), expected) != lines.end();
      },
      "the settings file has no line '" + std::string(expected) + "'");
}

void TogglesHalfWidthPunctuationFromLanguageBar(Editor& editor) {
  LanguageBarButton settings(kSettingsButton);
  LanguageBarButton fullHalf(kFullHalfButton);
  ExpectLabel(fullHalf, L"全");
  settings.SelectMenuItem(kToggleHalfWidthPunctuationItem);
  ExpectLabel(fullHalf, L"半");
  ExpectSettingsLine("HalfWidthPunctuationEnabled=1");
  editor.Type("<");
  editor.Expect(L",");
  settings.SelectMenuItem(kToggleHalfWidthPunctuationItem);
  ExpectLabel(fullHalf, L"全");
  ExpectSettingsLine("HalfWidthPunctuationEnabled=0");
}

constexpr const char* kKeptSettings[] = {"; kept by the language bar",
                                         "UnknownKey=kept", "BeepOnError=0"};

void KeepsOtherSettingsFromLanguageBar(Editor&) {
  LanguageBarButton settings(kSettingsButton);
  LanguageBarButton switchLanguage(kSwitchLanguageButton);
  ExpectLabel(switchLanguage, L"中");
  settings.SelectMenuItem(kToggleChineseConversionItem);
  ExpectLabel(switchLanguage, L"簡");
  ExpectSettingsLine("ChineseConversionEnabled=1");
  for (const char* line : kKeptSettings) ExpectSettingsLine(line);
}

void ShowsChangeOfAnotherProgramInLanguageBar(Editor&) {
  LanguageBarButton fullHalf(kFullHalfButton);
  ExpectLabel(fullHalf, L"全");
  ToggleHalfWidthPunctuationAsAnotherProgram();
  ExpectLabel(fullHalf, L"半", std::chrono::seconds(2));
}

std::vector<Typing> LanguageBarScenarios() {
  static const std::string keptSettings = [] {
    std::string lines;
    for (const char* line : kKeptSettings) lines += std::string(line) + "\n";
    return lines;
  }();
  return {
      {"half-width punctuation", TogglesHalfWidthPunctuationFromLanguageBar},
      {"keeps other settings", KeepsOtherSettingsFromLanguageBar,
       keptSettings.c_str()},
      {"two programs", ShowsChangeOfAnotherProgramInLanguageBar},
  };
}

void TypeInProgram(Editor& editor) {
  editor.Focus();
  editor.Type("su3cl3");
  editor.ExpectComposing(L"你好");
  editor.Type("{Down}2{Enter}");
  editor.Expect(L"妳好");
}

void AddNotepadScenario(std::vector<Scenario>& scenarios, const char* name,
                        const wchar_t* directory) {
  scenarios.push_back(
      {name, [directory] {
         ResetInputMethod();
         TypeInProgram(*OpenNotepad(SystemProgram(directory, L"notepad.exe")));
       }});
}

}  // namespace

std::vector<Scenario> AllScenarios() {
  std::vector<Scenario> scenarios;
  for (const ControlClass& control : kControls) {
    AddControlScenarios(scenarios, control);
  }
  for (const Typing& typing : LanguageBarScenarios()) {
    AddEditorScenario(scenarios, "[language bar] ", L"EDIT", typing);
  }
  AddNotepadScenario(scenarios, "[Notepad] choose and commit", L"System32");
  if (const std::wstring browser = BrowserPath(); !browser.empty()) {
    scenarios.push_back({"[browser] choose and commit", [browser] {
                           ResetInputMethod();
                           TypeInProgram(*OpenBrowser(browser));
                         }});
  } else {
    std::puts("SKIP browser: neither Edge nor Chrome is installed");
  }
  if (Is32BitTextServiceRegistered()) {
    AddNotepadScenario(scenarios, "[32-bit Notepad] choose and commit",
                       L"SysWOW64");
  } else {
    std::puts("SKIP 32-bit: the 32-bit text service is not registered");
  }
  return scenarios;
}

}  // namespace typing_test
