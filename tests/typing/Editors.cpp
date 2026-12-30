#include "Editors.h"

#include <filesystem>
#include <fstream>

#include "InputMethod.h"
#include "Keyboard.h"

namespace typing_test {

namespace {

constexpr std::wstring_view kTitleStart = L"text=[";
constexpr std::chrono::seconds kStartupPatience(60);

class OwnEditor : public Editor {
 public:
  OwnEditor(HWND edit, bool showsComposition)
      : edit_(edit), showsComposition_(showsComposition) {}

  void Focus() override {
    const HWND frame = GetParent(edit_);
    // A program that has just started can take the foreground back.
    Require(
        [this, frame] {
          SetForegroundWindow(frame);
          SetFocus(edit_);
          return GetForegroundWindow() == frame && GetFocus() == edit_;
        },
        "the edit control did not get the focus");
    ActivateInputMethod();
  }
  void Type(std::string_view script) override { TypeInOwnWindow(script); }
  std::wstring Text() override { return TextOf(edit_); }
  bool ShowsComposition() const override { return showsComposition_; }

 private:
  HWND edit_;
  bool showsComposition_;
};

// An editor of another process, which gives no sign of having received a key,
// so that the keys are typed at a steady pace.
class ProgramEditor : public Editor {
 public:
  explicit ProgramEditor(const std::wstring& commandLine)
      : program_(commandLine) {}

  void Focus() override {
    BringToForeground(window_);
    // This thread must have handled losing the focus before anything is typed.
    Require([] { return GetFocus() == nullptr; }, "the focus did not leave");
    Require([this] { return HasTextService(Owner()); },
            "the program did not load the text service");
  }
  void Type(std::string_view script) override { TypeSteadily(script); }

 protected:
  DWORD Owner() const {
    DWORD process = 0;
    GetWindowThreadProcessId(window_, &process);
    return process;
  }

  Program program_;
  HWND window_ = nullptr;
};

class NotepadEditor : public ProgramEditor {
 public:
  explicit NotepadEditor(const std::wstring& path) : ProgramEditor(path) {
    Require([this] { return FindEdit(); }, "Notepad did not open",
            kStartupPatience);
    // The edit control exists before Notepad activates itself, which would
    // take the foreground from whatever is focused next.
    ProgramEditor::Focus();
  }

  std::wstring Text() override { return TextOf(edit_); }
  bool ShowsComposition() const override { return false; }

 private:
  bool FindEdit() {
    window_ = nullptr;
    while ((window_ = FindWindowExW(nullptr, window_, L"Notepad", nullptr))) {
      if (Owner() != program_.id()) continue;
      for (const wchar_t* name : {L"Edit", L"RichEditD2DPT"}) {
        edit_ = FindWindowExW(window_, nullptr, name, nullptr);
        if (edit_) return true;
      }
    }
    return false;
  }

  HWND edit_ = nullptr;
};

// The page puts the text of its focused text area into the window title.
std::wstring MirrorPage() {
  const std::filesystem::path path =
      std::filesystem::temp_directory_path() / L"typing-test.html";
  std::ofstream(path)
      << "<!doctype html><meta charset=utf-8><textarea id=t></textarea><script>"
         "const show = () => document.title = 'text=[' + t.value + ']';"
         "t.addEventListener('input', show);"
         "t.addEventListener('focus', show);"
         "addEventListener('load', () => { t.focus(); show(); });"
         "</script>";
  return L"file:///" + path.generic_wstring();
}

std::wstring BrowserCommandLine(const std::wstring& path) {
  const std::filesystem::path profile =
      std::filesystem::temp_directory_path() / L"typing-test-browser";
  std::filesystem::remove_all(profile);
  return L"\"" + path + L"\" --no-first-run --no-default-browser-check" +
         L" --disable-sync --user-data-dir=\"" + profile.wstring() +
         L"\" --app=" + MirrorPage();
}

class BrowserEditor : public ProgramEditor {
 public:
  explicit BrowserEditor(const std::wstring& path)
      : ProgramEditor(BrowserCommandLine(path)) {
    Require([this] { return FindPage(); }, "the browser did not show the page",
            kStartupPatience);
  }

  std::wstring Text() override {
    const std::wstring title = Title(window_);
    const size_t end = title.rfind(L']');
    if (!title.starts_with(kTitleStart) || end == std::wstring::npos) {
      return title;
    }
    return title.substr(kTitleStart.size(), end - kTitleStart.size());
  }
  bool ShowsComposition() const override { return true; }

 private:
  static std::wstring Title(HWND window) {
    wchar_t title[512] = {};
    GetWindowTextW(window, title, 512);
    return title;
  }

  bool FindPage() {
    window_ = nullptr;
    while ((window_ = FindWindowExW(nullptr, window_, L"Chrome_WidgetWin_1",
                                    nullptr))) {
      if (Title(window_).starts_with(kTitleStart)) return true;
    }
    return false;
  }
};

std::wstring InstalledProgram(const wchar_t* name) {
  const std::wstring key =
      std::wstring(
          L"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\") +
      name;
  wchar_t path[MAX_PATH] = {};
  DWORD bytes = sizeof(path);
  RegGetValueW(HKEY_LOCAL_MACHINE, key.c_str(), nullptr, RRF_RT_REG_SZ, nullptr,
               path, &bytes);
  return path;
}

}  // namespace

void Editor::Expect(std::wstring_view expected, std::string_view what) {
  std::wstring actual;
  if (!WaitUntil([&] { return (actual = Text()) == expected; },
                 std::chrono::seconds(5))) {
    throw Failure(std::string(what) + ": expected '" + Utf8(expected) +
                  "', actual '" + Utf8(actual) + "'");
  }
}

void Editor::ExpectComposing(std::wstring_view expected) {
  if (ShowsComposition()) Expect(expected, "composition");
}

Window::Window(const wchar_t* editClass)
    : editClass_(editClass),
      frame_(CreateWindowExW(WS_EX_TOPMOST, L"STATIC", L"typing test",
                             WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 640,
                             420, nullptr, nullptr, nullptr, nullptr)) {}

Window::~Window() { DestroyWindow(frame_); }

std::unique_ptr<Editor> Window::AddEditor() {
  const HWND edit = CreateWindowExW(
      0, editClass_, L"", WS_CHILD | WS_VISIBLE | ES_MULTILINE, 0,
      editors_++ * 190, 620, 180, frame_, nullptr, nullptr, nullptr);
  const bool isRichEdit = std::wstring_view(editClass_) != L"EDIT";
  return std::make_unique<OwnEditor>(edit, isRichEdit);
}

std::unique_ptr<Editor> OpenNotepad(const std::wstring& path) {
  return std::make_unique<NotepadEditor>(path);
}

std::unique_ptr<Editor> OpenBrowser(const std::wstring& path) {
  return std::make_unique<BrowserEditor>(path);
}

std::wstring BrowserPath() {
  const std::wstring edge = InstalledProgram(L"msedge.exe");
  return edge.empty() ? InstalledProgram(L"chrome.exe") : edge;
}

}  // namespace typing_test
