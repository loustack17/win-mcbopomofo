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

#define WIN32_LEAN_AND_MEAN
#include <dwmapi.h>
#include <shellapi.h>
#include <uxtheme.h>
#include <windows.h>

#include <algorithm>
#include <array>
#include <cctype>
#include <cmath>
#include <cwchar>
#include <filesystem>
#include <fstream>
#include <functional>
#include <memory>
#include <mutex>
#include <string>

#include "CandidateWindow.h"
#include "CandidateWindowColors.h"
#include "InputController.h"
#include "Log.h"
#include "NamedPipe.h"
#include "PathCompat.h"
#include "RustCore.h"
#include "SettingsApp.h"
#include "TooltipWindow.h"
#include "UIInterface.h"
#include "UTF8Helper.h"
#include "UTFHelper.h"
#include "WindowsKeyBridge.h"
#include "resource.h"

#pragma comment(lib, "dwmapi.lib")
#pragma comment(lib, "uxtheme.lib")

using namespace McBopomofo;

#define WM_USER_TRAY (WM_USER + 1)
#define WM_SERVER_UI_CHANGED (WM_USER + 2)
#define IDM_RESTART 1001
#define IDM_EXIT 1002
#define IDM_STOP_SERVER 1011

constexpr const wchar_t* kServerSingleInstanceMutexName =
    L"Local\\WinMcBopomofoServerSingleInstance";
bool g_RestartRequested = false;
std::function<void()> g_ReloadSettingsCallback;
std::function<void(bool)> g_SaveServerLoggingEnabledCallback;

class ServerPopupController {
 public:
  struct PopupLayout {
    bool showCandidateWindow = false;
    bool showTooltipWindow = false;
    uint64_t ownerHwnd = 0;
    int anchorLeft = 0;
    int anchorTop = 0;
    int anchorRight = 0;
    int anchorBottom = 0;
  };

  void Create(HINSTANCE hInstance) {
    candidateWindow_.Create(hInstance);
    tooltipWindow_.Create(hInstance);
  }

  void Destroy() {
    candidateWindow_.Destroy();
    tooltipWindow_.Destroy();
  }

  void SetState(const IPC::StateUpdatePayload& state) {
    std::lock_guard<std::mutex> lock(mutex_);
    state_ = state;
  }

  void SetLayout(const PopupLayout& layout) {
    std::lock_guard<std::mutex> lock(mutex_);
    layout_ = layout;
    hasLayout_ = true;
  }

  void ApplyPending() {
    IPC::StateUpdatePayload state;
    PopupLayout layout;
    bool hasLayout = false;
    {
      std::lock_guard<std::mutex> lock(mutex_);
      state = state_;
      layout = layout_;
      hasLayout = hasLayout_;
    }

    RECT anchor = {static_cast<LONG>(layout.anchorLeft),
                   static_cast<LONG>(layout.anchorTop),
                   static_cast<LONG>(layout.anchorRight),
                   static_cast<LONG>(layout.anchorBottom)};

    if (!hasLayout ||
        (!layout.showCandidateWindow && !layout.showTooltipWindow)) {
      candidateWindow_.Hide();
      tooltipWindow_.Hide();
      return;
    }

    HWND owner =
        reinterpret_cast<HWND>(static_cast<uintptr_t>(layout.ownerHwnd));

    const bool showTooltip = layout.showTooltipWindow && !state.tooltip.empty();
    const bool showCandidate =
        layout.showCandidateWindow && !state.candidates.empty();

    if (showTooltip) {
      tooltipWindow_.SetOwnerWindow(owner);
      tooltipWindow_.UpdateUI(state.tooltip);
    } else {
      tooltipWindow_.Hide();
    }

    if (showCandidate) {
      candidateWindow_.SetOwnerWindow(owner);
      CandidateWindow::UpdateUIRequest request;
      request.candidates = state.candidates;
      request.cursorIndex = state.candidateIndex;
      request.forceVertical = state.forceVertical;
      request.selectionStyle = state.selectionStyle;
      request.candidateFontSize = state.candidateFontSize;
      request.hint = state.hint;
      request.candidateWindowVertical = state.candidateWindowVertical;
      request.candidateKeys = state.candidateKeys;
      request.candidateKeysCount = state.candidateKeysCount;
      request.colors = state.candidateWindowColors;
      candidateWindow_.UpdateUI(request);
    } else {
      candidateWindow_.Hide();
    }

    MoveWindows(anchor, showCandidate, showTooltip);
  }

 private:
  void MoveWindows(const RECT& anchor, bool showCandidate, bool showTooltip) {
    if (!showCandidate && !showTooltip) {
      return;
    }

    POINT ptTopLeft = {anchor.left, anchor.top};
    HMONITOR hMonitor = MonitorFromPoint(ptTopLeft, MONITOR_DEFAULTTONEAREST);
    MONITORINFO mi = {0};
    mi.cbSize = sizeof(MONITORINFO);
    GetMonitorInfoW(hMonitor, &mi);

    const int screenBottom = mi.rcWork.bottom;
    const int screenRight = mi.rcWork.right;
    const int screenLeft = mi.rcWork.left;

    const int candidateHeight =
        showCandidate ? candidateWindow_.GetHeight() : 0;
    const int candidateWidth = showCandidate ? candidateWindow_.GetWidth() : 0;
    const int tooltipHeight = showTooltip ? tooltipWindow_.GetHeight() : 0;
    const int tooltipWidth = showTooltip ? tooltipWindow_.GetWidth() : 0;
    const int gap = showCandidate && showTooltip ? 4 : 0;
    const int totalRequiredHeight = tooltipHeight + gap + candidateHeight;
    const int yBelow = anchor.bottom + 10;

    int candidateY = 0;
    int tooltipY = 0;
    if (yBelow + totalRequiredHeight > screenBottom) {
      candidateY = anchor.top - candidateHeight - 10;
      tooltipY = candidateY - tooltipHeight - gap;
    } else {
      tooltipY = yBelow;
      candidateY = yBelow + (showTooltip ? tooltipHeight + gap : 0);
    }

    int x = anchor.left;
    const int maxWidth = std::max(candidateWidth, tooltipWidth);
    if (x + maxWidth > screenRight) {
      x = screenRight - maxWidth;
    }
    if (x < screenLeft) {
      x = screenLeft;
    }

    if (showTooltip) {
      tooltipWindow_.Move(x, tooltipY);
    }
    if (showCandidate) {
      candidateWindow_.Move(x, candidateY);
    }
  }

  std::mutex mutex_;
  IPC::StateUpdatePayload state_;
  PopupLayout layout_;
  bool hasLayout_ = false;
  CandidateWindow candidateWindow_;
  TooltipWindow tooltipWindow_;
};

ServerPopupController* g_ServerPopupController = nullptr;

namespace {

constexpr const char* kDisabledAppsFilename = "disabled-apps.txt";
constexpr const char* kDefaultDisabledApps[] = {
    "SheepShaver.exe",
};

std::string NormalizeProcessName(std::string value) {
  size_t start = 0;
  while (start < value.size() &&
         std::isspace(static_cast<unsigned char>(value[start]))) {
    ++start;
  }

  size_t end = value.size();
  while (end > start &&
         std::isspace(static_cast<unsigned char>(value[end - 1]))) {
    --end;
  }

  value = value.substr(start, end - start);
  size_t slash = value.find_last_of("\\/");
  if (slash != std::string::npos) {
    value.erase(0, slash + 1);
  }

  std::transform(
      value.begin(), value.end(), value.begin(),
      [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
  return value;
}

std::filesystem::path DisabledAppsPath(const std::string& userDir) {
  return std::filesystem::path(Utf8ToUtf16(userDir)) / kDisabledAppsFilename;
}

void EnsureDisabledAppsFile(const std::filesystem::path& path) {
  if (std::filesystem::exists(path)) {
    return;
  }

  std::filesystem::create_directories(path.parent_path());

  std::ofstream file(path);
  if (!file) {
    FCITX_MCBOPOMOFO_INFO()
        << "Failed to create disabled apps file: " << Utf16ToUtf8(path.wstring());
    return;
  }

  file << "# One process name per line. Matching is case-insensitive.\n";
  for (const char* app : kDefaultDisabledApps) {
    file << app << "\n";
  }
  FCITX_MCBOPOMOFO_INFO() << "Created disabled apps file: " << Utf16ToUtf8(path.wstring());
}

bool IsProcessDisabledByList(const std::filesystem::path& path,
                             const std::string& processName) {
  const std::string normalizedProcess = NormalizeProcessName(processName);
  if (normalizedProcess.empty()) {
    return false;
  }

  std::ifstream file(path);
  if (!file) {
    return false;
  }

  std::string line;
  while (std::getline(file, line)) {
    const std::string normalizedLine = NormalizeProcessName(line);
    if (normalizedLine.empty() || normalizedLine[0] == '#' ||
        normalizedLine[0] == ';') {
      continue;
    }
    if (normalizedLine == normalizedProcess) {
      return true;
    }
  }
  return false;
}

bool IsDarkModeEnabled() {
  HKEY hKey;
  DWORD value = 0;
  DWORD size = sizeof(value);
  if (RegOpenKeyExW(
          HKEY_CURRENT_USER,
          L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
          0, KEY_READ, &hKey) == ERROR_SUCCESS) {
    RegQueryValueExW(hKey, L"AppsUseLightTheme", nullptr, nullptr,
                     reinterpret_cast<LPBYTE>(&value), &size);
    RegCloseKey(hKey);
  }
  return value == 0;
}

void ApplyDarkThemeToWindow(HWND hwnd) {
  BOOL dark = IsDarkModeEnabled();
  DwmSetWindowAttribute(hwnd, 20 /* DWMWA_USE_IMMERSIVE_DARK_MODE */, &dark,
                        sizeof(dark));
  SetWindowTheme(hwnd, dark ? L"DarkMode_Explorer" : L"Explorer", nullptr);
}

void LogDataFileStatus(const char* label, const std::filesystem::path& path) {
  FCITX_MCBOPOMOFO_INFO() << label << ": " << Utf16ToUtf8(path.wstring())
                          << ", exists: " << std::filesystem::exists(path);
}

void OpenFileInExplorer(const std::wstring& path) {
  std::wstring args = L"/select,\"" + path + L"\"";
  ShellExecuteW(nullptr, L"open", L"explorer.exe", args.c_str(), nullptr,
                SW_SHOWNORMAL);
}

void OpenLogFolder() {
  std::wstring logPath = GetLogFilePath();
  if (logPath.empty()) {
    return;
  }

  OpenFileInExplorer(logPath);
}

bool& ToggledValue(McbSettings& settings, IPC::ToggledSetting setting) {
  switch (setting) {
    case IPC::ToggledSetting::kAssociatedPhrases:
      return settings.offersAssociatedPhrases;
    case IPC::ToggledSetting::kHalfWidthPunctuation:
      return settings.halfWidthPunctuation;
    case IPC::ToggledSetting::kChineseConversion:
      return settings.chineseConversion;
    case IPC::ToggledSetting::kFontAnnotation:
      break;
  }
  return settings.fontAnnotation;
}

std::string SerializeLanguageBarSettingsOf(const McbSettings& settings) {
  IPC::LanguageBarSettingsPayload payload;
  payload.associatedPhrases = settings.offersAssociatedPhrases;
  payload.halfWidthPunctuation = settings.halfWidthPunctuation;
  payload.chineseConversion = settings.chineseConversion;
  payload.fontAnnotation = settings.fontAnnotation;
  return IPC::SerializeLanguageBarSettings(payload);
}

void ToggleLogging() {
  bool enabled = !ServerLoggingEnabled();
  SetServerLoggingEnabled(enabled);
  if (g_SaveServerLoggingEnabledCallback) {
    g_SaveServerLoggingEnabledCallback(enabled);
  }
  if (enabled) {
    FCITX_MCBOPOMOFO_INFO() << "Logging enabled.";
  }
}

void RestartServer() {
  g_RestartRequested = true;
  PostQuitMessage(0);
}

void TraceLog() {
  std::wstring logPath = GetLogFilePath();
  if (logPath.empty()) {
    return;
  }

  std::wstring args = L"-NoExit -Command \"Get-Content -Path '" + logPath +
                      L"' -Wait -Tail 50\"";
  ShellExecuteW(nullptr, L"open", L"powershell.exe", args.c_str(), nullptr,
                SW_SHOWNORMAL);
}

static void RelaunchCurrentProcess() {
  std::wstring commandLine = GetCommandLineW();
  STARTUPINFOW si = {};
  si.cb = sizeof(si);
  PROCESS_INFORMATION pi = {};
  std::wstring mutableCommandLine = commandLine;
  if (CreateProcessW(nullptr, mutableCommandLine.data(), nullptr, nullptr,
                     FALSE, 0, nullptr, nullptr, &si, &pi)) {
    CloseHandle(pi.hThread);
    CloseHandle(pi.hProcess);
  }
}

static void EnablePerMonitorDpiAwareness() {
  HMODULE user32 = GetModuleHandleW(L"user32.dll");
  if (user32) {
    using SetProcessDpiAwarenessContextFn =
        BOOL(WINAPI*)(DPI_AWARENESS_CONTEXT);
    auto setProcessDpiAwarenessContext =
        reinterpret_cast<SetProcessDpiAwarenessContextFn>(
            GetProcAddress(user32, "SetProcessDpiAwarenessContext"));
    if (setProcessDpiAwarenessContext &&
        setProcessDpiAwarenessContext(
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)) {
      return;
    }
  }

  SetProcessDPIAware();
}

}  // namespace

static bool IsSystemColorSettingsChange(UINT msg, LPARAM lParam) {
  if (msg == WM_DWMCOLORIZATIONCOLORCHANGED || msg == WM_THEMECHANGED ||
      msg == WM_SYSCOLORCHANGE) {
    return true;
  }
  if (msg != WM_SETTINGCHANGE) {
    return false;
  }

  if (lParam == 0) {
    return true;
  }

  const auto area = reinterpret_cast<LPCWSTR>(lParam);
  return wcscmp(area, L"ImmersiveColorSet") == 0 ||
         wcscmp(area, L"WindowsThemeElement") == 0 ||
         wcscmp(area, L"UserPreferences") == 0 || wcscmp(area, L"Policy") == 0;
}

class ServerUI : public UIInterface {
 public:
  IPC::StateUpdatePayload currentState;

  void reset() override {
    std::string savedCommit = currentState.commitString;
    currentState = IPC::StateUpdatePayload();
    currentState.commitString = savedCommit;
  }

  void commitString(const std::string& text) override {
    currentState.commitString += text;
  }

  void update(const IPC::StateUpdatePayload& state) override {
    std::string savedCommit = currentState.commitString;
    currentState = state;
    currentState.commitString = savedCommit;
  }
};

static std::string LoadLocalizedString(UINT id) {
  return Utf16ToUtf8(LoadLocalizedStringW(GetModuleHandle(NULL), id));
}

static InputController::LocalizedStrings LoadInputStrings() {
  InputController::LocalizedStrings strings;
  strings.cursorBetweenSyllables =
      LoadLocalizedString(IDS_CURSOR_BETWEEN_SYLLABLES);
  strings.syllablesRequired = LoadLocalizedString(IDS_SYLLABLES_REQUIRED);
  strings.syllablesMaximum = LoadLocalizedString(IDS_SYLLABLES_MAXIMUM);
  strings.phraseAlreadyExists = LoadLocalizedString(IDS_PHRASE_ALREADY_EXISTS);
  strings.pressEnterToAddThePhrase =
      LoadLocalizedString(IDS_PRESS_ENTER_TO_ADD_THE_PHRASE);
  strings.markingNotAvailable =
      LoadLocalizedString(IDS_MARKING_NOT_AVAILABLE_IN_FONT_ANNOTATION_MODE);
  strings.fontAnnotationTooltip =
      LoadLocalizedString(IDS_FONT_ANNOTATION_MODE_TOOLTIP);
  strings.fontAnnotationTooltipAdvanced =
      LoadLocalizedString(IDS_FONT_ANNOTATION_MODE_TOOLTIP_ADVANCED);
  strings.boost = LoadLocalizedString(IDS_BOOST);
  strings.exclude = LoadLocalizedString(IDS_EXCLUDE);
  strings.cancel = LoadLocalizedString(IDS_CANCEL);
  strings.boostPrompt = LoadLocalizedString(IDS_BOOST_PROMPT);
  strings.excludePrompt = LoadLocalizedString(IDS_EXCLUDE_PROMPT);
  return strings;
}

#define IDM_SETTINGS 1003
#define IDM_OPEN_USER_PHRASES 1004
#define IDM_OPEN_EXCLUDED_PHRASES 1005
#define IDM_OPEN_USER_DIR 1006
#define IDM_OPEN_LOG_FOLDER 1008
#define IDM_TOGGLE_LOGGING 1009
#define IDM_TRACE_LOG 1010

static UINT TaskbarCreatedMessage() {
  static const UINT message = RegisterWindowMessageW(L"TaskbarCreated");
  return message;
}

static void InitializeTrayIconData(HWND hwnd, NOTIFYICONDATAW& nid) {
  HINSTANCE hInst = GetModuleHandle(NULL);
  nid = {sizeof(NOTIFYICONDATAW)};
  nid.hWnd = hwnd;
  nid.uID = 1u;
  nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
  nid.uCallbackMessage = WM_USER_TRAY;
  nid.hIcon = LoadIconW(hInst, MAKEINTRESOURCEW(IDI_ICON_APP));
  wcscpy_s(nid.szTip, LoadLocalizedStringW(hInst, IDS_TRAY_TIP).c_str());
}

static void AddTrayIcon(HWND hwnd) {
  NOTIFYICONDATAW nid = {sizeof(NOTIFYICONDATAW)};
  InitializeTrayIconData(hwnd, nid);
  Shell_NotifyIconW(NIM_ADD, &nid);
}

static LRESULT CALLBACK TrayWndProc(HWND hwnd, UINT msg, WPARAM wParam,
                                    LPARAM lParam) {
  if (msg == WM_CLOSE) {
    PostQuitMessage(0);
    return 0;
  } else if (msg == WM_QUERYENDSESSION) {
    return TRUE;
  } else if (msg == WM_ENDSESSION) {
    if (wParam) {
      PostQuitMessage(0);
    }
    return 0;
  } else if (msg == TaskbarCreatedMessage()) {
    AddTrayIcon(hwnd);
    return 0;
  } else if (msg == WM_USER_TRAY) {
    if (LOWORD(lParam) == WM_RBUTTONUP) {
      POINT pt;
      GetCursorPos(&pt);
      HMENU hMenu = CreatePopupMenu();

      UINT loggingFlags = MF_BYPOSITION | MF_STRING;
      if (ServerLoggingEnabled()) {
        loggingFlags |= MF_CHECKED;
      }

      HINSTANCE hInst = GetModuleHandle(NULL);

      InsertMenuW(hMenu, 0xFFFFFFFFU, MF_BYPOSITION | MF_STRING, IDM_SETTINGS,
                  LoadLocalizedStringW(hInst, IDS_SETTINGS).c_str());
      InsertMenuW(hMenu, 0xFFFFFFFFU, MF_BYPOSITION | MF_SEPARATOR, 0, NULL);
      InsertMenuW(hMenu, 0xFFFFFFFFU, MF_BYPOSITION | MF_STRING,
                  IDM_OPEN_USER_PHRASES,
                  LoadLocalizedStringW(hInst, IDS_EDIT_USER_PHRASES).c_str());
      InsertMenuW(
          hMenu, 0xFFFFFFFFU, MF_BYPOSITION | MF_STRING,
          IDM_OPEN_EXCLUDED_PHRASES,
          LoadLocalizedStringW(hInst, IDS_EDIT_EXCLUDED_PHRASES).c_str());
      InsertMenuW(
          hMenu, 0xFFFFFFFFU, MF_BYPOSITION | MF_STRING, IDM_OPEN_USER_DIR,
          LoadLocalizedStringW(hInst, IDS_OPEN_USER_DATA_FOLDER).c_str());
      InsertMenuW(hMenu, 0xFFFFFFFFU, MF_BYPOSITION | MF_SEPARATOR, 0, NULL);
      InsertMenuW(hMenu, 0xFFFFFFFFU, MF_BYPOSITION | MF_STRING,
                  IDM_OPEN_LOG_FOLDER,
                  LoadLocalizedStringW(hInst, IDS_OPEN_LOG_FOLDER).c_str());
      InsertMenuW(hMenu, 0xFFFFFFFFU, loggingFlags, IDM_TOGGLE_LOGGING,
                  LoadLocalizedStringW(hInst, IDS_ENABLE_LOGGING).c_str());
      InsertMenuW(hMenu, 0xFFFFFFFFU, MF_BYPOSITION | MF_STRING, IDM_TRACE_LOG,
                  LoadLocalizedStringW(hInst, IDS_TRACE_LOG).c_str());
      InsertMenuW(hMenu, 0xFFFFFFFFU, MF_BYPOSITION | MF_SEPARATOR, 0, NULL);
      InsertMenuW(hMenu, 0xFFFFFFFFU, MF_BYPOSITION | MF_STRING, IDM_RESTART,
                  LoadLocalizedStringW(hInst, IDS_RESTART_SERVER).c_str());
      InsertMenuW(hMenu, 0xFFFFFFFFU, MF_BYPOSITION | MF_STRING,
                  IDM_STOP_SERVER,
                  LoadLocalizedStringW(hInst, IDS_STOP_SERVER).c_str());
      ApplyDarkThemeToWindow(hwnd);
      SetForegroundWindow(hwnd);
      TrackPopupMenu(hMenu, TPM_BOTTOMALIGN | TPM_LEFTALIGN, pt.x, pt.y, 0,
                     hwnd, NULL);
      DestroyMenu(hMenu);
    }
    return 0;
  } else if (msg == WM_COMMAND) {
    if (LOWORD(wParam) == IDM_EXIT) {
      PostQuitMessage(0);
    } else if (LOWORD(wParam) == IDM_SETTINGS) {
      OpenSettingsApp();
    } else if (LOWORD(wParam) == IDM_OPEN_USER_PHRASES) {
      std::string path = fcitx5_compat::userDirectory() + "/user.txt";
      ShellExecuteW(NULL, L"open", Utf8ToUtf16(path).c_str(), NULL, NULL,
                    SW_SHOW);
    } else if (LOWORD(wParam) == IDM_OPEN_EXCLUDED_PHRASES) {
      std::string path = fcitx5_compat::userDirectory() + "/exclude.txt";
      ShellExecuteW(NULL, L"open", Utf8ToUtf16(path).c_str(), NULL, NULL,
                    SW_SHOW);
    } else if (LOWORD(wParam) == IDM_OPEN_USER_DIR) {
      std::string path = fcitx5_compat::userDirectory();
      ShellExecuteW(NULL, L"open", Utf8ToUtf16(path).c_str(), NULL, NULL,
                    SW_SHOW);
    } else if (LOWORD(wParam) == IDM_OPEN_LOG_FOLDER) {
      OpenLogFolder();
    } else if (LOWORD(wParam) == IDM_TOGGLE_LOGGING) {
      ToggleLogging();
    } else if (LOWORD(wParam) == IDM_TRACE_LOG) {
      TraceLog();
    } else if (LOWORD(wParam) == IDM_RESTART) {
      RestartServer();
    } else if (LOWORD(wParam) == IDM_STOP_SERVER) {
      PostQuitMessage(0);
    }
    return 0;
  } else if (IsSystemColorSettingsChange(msg, lParam)) {
    if (g_ReloadSettingsCallback) {
      FCITX_MCBOPOMOFO_INFO()
          << "System color settings changed; reloading settings.";
      g_ReloadSettingsCallback();
    }
    return 0;
  } else if (msg == WM_SERVER_UI_CHANGED) {
    if (g_ServerPopupController) {
      g_ServerPopupController->ApplyPending();
    }
    return 0;
  }
  return DefWindowProc(hwnd, msg, wParam, lParam);
}

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
  EnablePerMonitorDpiAwareness();

  HANDLE hSingleInstanceMutex =
      CreateMutexW(nullptr, TRUE, kServerSingleInstanceMutexName);
  if (hSingleInstanceMutex && GetLastError() == ERROR_ALREADY_EXISTS) {
    return 0;
  }

  HINSTANCE hInst = GetModuleHandle(NULL);
  FCITX_MCBOPOMOFO_INFO() << Utf16ToUtf8(
      LoadLocalizedStringW(hInst, IDS_DAEMON_STARTING));

  WCHAR szExePath[MAX_PATH];
  GetModuleFileNameW(NULL, szExePath, MAX_PATH);
  std::filesystem::path exeDir = std::filesystem::path(szExePath).parent_path();

  std::filesystem::path dataDir = exeDir / "data";
  if (!std::filesystem::exists(dataDir) && std::filesystem::exists("data")) {
    dataDir = std::filesystem::absolute("data");
  }
  const std::string userDir = fcitx5_compat::userDirectory();
  const LanguageDataHandle languageData =
      OpenLanguageData(Utf16ToUtf8(dataDir.wstring()), userDir);

  int argc = 0;
  LPWSTR* argv = CommandLineToArgvW(GetCommandLineW(), &argc);
  if (argv != nullptr && argc >= 2) {
    std::string dataPath = Utf16ToUtf8(argv[1]);
    LogDataFileStatus("Language model data file (custom override)", dataPath);
    mcb_language_data_load_model(languageData.get(), ToSlice(dataPath));
  }
  LocalFree(argv);

  if (!mcb_language_data_is_model_loaded(languageData.get())) {
    FCITX_MCBOPOMOFO_ERROR() << "Failed to load language model.";
    if (hSingleInstanceMutex) {
      ReleaseMutex(hSingleInstanceMutex);
      CloseHandle(hSingleInstanceMutex);
    }
    return 1;
  }

  std::string dictionaryServiceJsonPath =
      (exeDir / "data" / "dictionary_service.json").string();
  LogDataFileStatus("Dictionary service file", dictionaryServiceJsonPath);
  ServerUI ui;
  ServerPopupController popupController;
  g_ServerPopupController = &popupController;
  InputController controller(languageData, &ui, LoadInputStrings());
  if (!userDir.empty()) {
    controller.setCandidateUsagePath(
        std::filesystem::path(Utf8ToUtf16(userDir)) / "candidate-usage.txt");
  }
  controller.loadDictionaryServices(dictionaryServiceJsonPath);
  FCITX_MCBOPOMOFO_INFO() << "Dictionary service load attempted from: "
                          << dictionaryServiceJsonPath;

  controller.setDataDirectory(exeDir / "data");

  const SettingsFileHandle settingsFile = OpenSettingsFile(userDir);
  McbSettings settings = mcb_settings_default();
  const std::string settingsPath = userDir + "\\mcbopomofo.ini";

  // An unreadable file leaves the settings of the last successful read.
  auto applySettings = [&]() {
    mcb_settings_file_read(settingsFile.get(), &settings);
    controller.applySettings(settings);
    SetServerLoggingEnabled(settings.serverLogging);
    FCITX_MCBOPOMOFO_INFO() << "Settings applied: ChineseConversionEnabled="
                            << settings.chineseConversion;
  };
  applySettings();
  controller.setCandidateWindowColors(ReadCandidateWindowColors());
  std::mutex reloadMutex;

  std::filesystem::path disabledAppsPath = DisabledAppsPath(userDir);
  EnsureDisabledAppsFile(disabledAppsPath);
  HWND hwndTray = nullptr;

  auto reloadSettings = [&]() {
    FCITX_MCBOPOMOFO_INFO() << "Reloading settings from: " << settingsPath;
    applySettings();
    controller.setCandidateWindowColors(ReadCandidateWindowColors());
    controller.refreshUI();
    popupController.SetState(ui.currentState);
    if (hwndTray) {
      PostMessageW(hwndTray, WM_SERVER_UI_CHANGED, 0, 0);
    }
  };
  g_ReloadSettingsCallback = [&]() {
    std::lock_guard<std::mutex> lock(reloadMutex);
    reloadSettings();
  };
  // Makes one change on top of what the file holds now.
  auto changeSettingsFile = [&](auto change) {
    McbSettings current{};
    if (!mcb_settings_file_read(settingsFile.get(), &current)) {
      return false;
    }
    change(current);
    return mcb_settings_file_write(settingsFile.get(), &current);
  };
  g_SaveServerLoggingEnabledCallback = [&](bool enabled) {
    std::lock_guard<std::mutex> lock(reloadMutex);
    changeSettingsFile(
        [&](McbSettings& current) { current.serverLogging = enabled; });
  };

  auto reloadChangedFiles = [&]() {
    std::lock_guard<std::mutex> lock(reloadMutex);
    if (mcb_settings_file_has_changed(settingsFile.get())) {
      FCITX_MCBOPOMOFO_INFO() << "Settings file changed; reloading settings.";
      reloadSettings();
    }
    mcb_language_data_reload_user_files(languageData.get());
  };
  FCITX_MCBOPOMOFO_INFO() << "Watching settings file: " << settingsPath;

  FCITX_MCBOPOMOFO_INFO() << "Starting Named Pipe server at " << IPC::PIPE_NAME;

  std::unique_ptr<void, decltype(&mcb_composition_owner_free)> owner(
      mcb_composition_owner_new(), &mcb_composition_owner_free);

  auto takeKeptText = [&](uint64_t clientId) {
    std::string text;
    mcb_composition_owner_take_text(owner.get(), clientId, AppendTo(text));
    return text;
  };

  // A client that takes over does not see what the previous one was composing.
  auto handOver = [&](uint64_t clientId) {
    const bool composing = !ui.currentState.composingBuffer.empty() ||
                           !ui.currentState.candidates.empty();
    if (!mcb_composition_owner_is(owner.get(), clientId) && composing) {
      controller.reset();
    }
    mcb_composition_owner_hand_over(owner.get(), clientId,
                                    ToSlice(ui.currentState.commitString));
    ui.currentState.commitString.clear();
  };

  // Shows the state and sends it, after the text kept for the client.
  auto reply = [&](uint64_t clientId) {
    popupController.SetState(ui.currentState);
    if (hwndTray) {
      PostMessageW(hwndTray, WM_SERVER_UI_CHANGED, 0, 0);
    }
    IPC::StateUpdatePayload state = ui.currentState;
    state.commitString.insert(0, takeKeptText(clientId));
    return IPC::SerializeStateUpdate(state);
  };

  auto replyWithoutTouching = [&](uint64_t clientId) {
    IPC::StateUpdatePayload state;
    state.consumed = true;
    state.commitString = takeKeptText(clientId);
    return IPC::SerializeStateUpdate(state);
  };

  IPC::NamedPipeServer server(IPC::PIPE_NAME, [&](const std::string& req) {
    std::lock_guard<std::mutex> lock(reloadMutex);

    // Reset UI payload before processing
    ui.currentState.commitString.clear();

    IPC::KeyEventPayload keyReq;
    if (IPC::DeserializeKeyEvent(req, keyReq)) {
      FCITX_MCBOPOMOFO_INFO()
          << "IPC Recv: VK=" << keyReq.vk << ", ASCII=" << keyReq.ascii
          << ", SHIFT=" << keyReq.shift << ", CTRL=" << keyReq.ctrl;
      handOver(keyReq.clientId);
      ui.currentState.consumed = controller.handleKey(mapIpcKey(keyReq));
      if (keyReq.hasCoords) {
        ServerPopupController::PopupLayout layout;
        layout.showCandidateWindow = !ui.currentState.candidates.empty();
        layout.showTooltipWindow = !ui.currentState.tooltip.empty();
        layout.ownerHwnd = keyReq.ownerHwnd;
        layout.anchorLeft = keyReq.anchorLeft;
        layout.anchorTop = keyReq.anchorTop;
        layout.anchorRight = keyReq.anchorRight;
        layout.anchorBottom = keyReq.anchorBottom;
        popupController.SetLayout(layout);
      }
      return reply(keyReq.clientId);
    }

    IPC::SelectCandidatePayload selReq;
    if (IPC::DeserializeSelectCandidate(req, selReq)) {
      FCITX_MCBOPOMOFO_INFO()
          << "IPC Recv: SELECT_CANDIDATE Index=" << selReq.index;
      // Another client has no list of its own to select from.
      if (!mcb_composition_owner_is(owner.get(), selReq.clientId)) {
        return replyWithoutTouching(selReq.clientId);
      }
      controller.selectCandidate(selReq.index);
      ui.currentState.consumed = true;
      return reply(selReq.clientId);
    }

    if (IPC::IsReloadSettingsCommand(req)) {
      FCITX_MCBOPOMOFO_INFO() << "IPC Recv: RELOAD_SETTINGS";
      reloadSettings();
      ui.currentState.consumed = true;
      popupController.SetState(ui.currentState);
      if (hwndTray) {
        PostMessageW(hwndTray, WM_SERVER_UI_CHANGED, 0, 0);
      }
      return IPC::SerializeStateUpdate(ui.currentState);
    }

    IPC::ResetPayload resetReq;
    if (IPC::DeserializeReset(req, resetReq)) {
      FCITX_MCBOPOMOFO_INFO() << "IPC Recv: RESET";
      if (!mcb_composition_owner_is(owner.get(), resetReq.clientId)) {
        return replyWithoutTouching(resetReq.clientId);
      }
      controller.reset();
      ui.currentState.consumed = true;
      return reply(resetReq.clientId);
    }

    if (IPC::IsOpenSettingsCommand(req)) {
      FCITX_MCBOPOMOFO_INFO() << "IPC Recv: OPEN_SETTINGS";
      OpenSettingsApp();
      ui.currentState.consumed = true;
      popupController.SetState(ui.currentState);
      if (hwndTray) {
        PostMessageW(hwndTray, WM_SERVER_UI_CHANGED, 0, 0);
      }
      return IPC::SerializeStateUpdate(ui.currentState);
    }

    if (IPC::IsGetSettingsCommand(req)) {
      FCITX_MCBOPOMOFO_INFO() << "IPC Recv: GET_SETTINGS";
      IPC::ClientSettingsPayload payload;
      payload.shiftToggleOpenClose = settings.shiftToggleOpenClose;
      return IPC::SerializeClientSettings(payload);
    }

    if (IPC::IsGetLanguageBarSettingsCommand(req)) {
      FCITX_MCBOPOMOFO_INFO() << "IPC Recv: GET_LANGUAGE_BAR_SETTINGS";
      return SerializeLanguageBarSettingsOf(settings);
    }

    IPC::ToggleSettingPayload toggleReq;
    if (IPC::DeserializeToggleSetting(req, toggleReq)) {
      FCITX_MCBOPOMOFO_INFO() << "IPC Recv: TOGGLE_SETTING Setting="
                              << static_cast<int>(toggleReq.setting);
      const bool changed = changeSettingsFile([&](McbSettings& current) {
        bool& value = ToggledValue(current, toggleReq.setting);
        value = !value;
      });
      if (changed) {
        reloadSettings();
      }
      return SerializeLanguageBarSettingsOf(settings);
    }

    IPC::ProcessDisabledQueryPayload processDisabledQuery;
    if (IPC::DeserializeProcessDisabledQuery(req, processDisabledQuery)) {
      IPC::ProcessDisabledResponsePayload payload;
      payload.disabled = IsProcessDisabledByList(
          disabledAppsPath, processDisabledQuery.processName);
      FCITX_MCBOPOMOFO_INFO() << "IPC Recv: IS_PROCESS_DISABLED process="
                              << processDisabledQuery.processName
                              << " disabled=" << payload.disabled;
      return IPC::SerializeProcessDisabledResponse(payload);
    }

    IPC::ClientLogPayload clientLogReq;
    if (IPC::DeserializeClientLog(req, clientLogReq)) {
      FCITX_MCBOPOMOFO_INFO()
          << "TIP[" << clientLogReq.processId << "][+" << clientLogReq.elapsedMs
          << "ms] " << clientLogReq.message;
      return std::string("1");
    }

    FCITX_MCBOPOMOFO_WARN() << "IPC Failed to deserialize request.";
    return std::string();
  });

  // Create a hidden window for the Tray Icon
  WNDCLASSEXW wcex = {sizeof(WNDCLASSEXW)};
  wcex.lpfnWndProc = TrayWndProc;
  wcex.hInstance = GetModuleHandle(NULL);
  wcex.hIcon = LoadIconW(wcex.hInstance, MAKEINTRESOURCEW(IDI_ICON_APP));
  wcex.hIconSm = LoadIconW(wcex.hInstance, MAKEINTRESOURCEW(IDI_ICON_APP));
  wcex.lpszClassName = L"WinMcBopomofoServerTray";
  RegisterClassExW(&wcex);

  hwndTray = CreateWindowExW(0, L"WinMcBopomofoServerTray", L"", WS_OVERLAPPED,
                             0, 0, 0, 0, nullptr, NULL, wcex.hInstance, NULL);
  popupController.Create(hInst);

  NOTIFYICONDATAW nid = {sizeof(NOTIFYICONDATAW)};
  InitializeTrayIconData(hwndTray, nid);
  Shell_NotifyIconW(NIM_ADD, &nid);

  server.Start();

  FCITX_MCBOPOMOFO_INFO() << Utf16ToUtf8(
      LoadLocalizedStringW(hInst, IDS_SERVER_RUNNING));

  // Standard message loop to keep the process alive and poll file changes.
  MSG msg;
  bool running = true;
  while (running) {
    DWORD waitResult =
        MsgWaitForMultipleObjects(0, nullptr, FALSE, 1000, QS_ALLINPUT);
    if (waitResult == WAIT_TIMEOUT) {
      reloadChangedFiles();
      continue;
    }

    while (PeekMessage(&msg, NULL, 0, 0, PM_REMOVE)) {
      if (msg.message == WM_QUIT) {
        running = false;
        break;
      }
      TranslateMessage(&msg);
      DispatchMessage(&msg);
    }
  }

  server.Stop();
  popupController.Destroy();
  Shell_NotifyIconW(NIM_DELETE, &nid);
  DestroyWindow(hwndTray);
  g_ServerPopupController = nullptr;
  g_SaveServerLoggingEnabledCallback = nullptr;

  if (hSingleInstanceMutex) {
    ReleaseMutex(hSingleInstanceMutex);
    CloseHandle(hSingleInstanceMutex);
  }

  g_ReloadSettingsCallback = nullptr;

  if (g_RestartRequested) {
    RelaunchCurrentProcess();
  }

  return 0;
}
