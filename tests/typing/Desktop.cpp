#include "Desktop.h"

#include <imm.h>  // needs windows.h, which Desktop.h includes
#include <psapi.h>

#include <algorithm>
#include <cstring>
#include <vector>

namespace typing_test {

namespace {

constexpr DWORD kMessageTimeoutMs = 3000;

void DispatchPendingMessages() {
  MSG message;
  while (PeekMessageW(&message, nullptr, 0, 0, PM_REMOVE)) {
    TranslateMessage(&message);
    DispatchMessageW(&message);
  }
}

class Clipboard {
 public:
  Clipboard() {
    Require([] { return OpenClipboard(nullptr) != FALSE; },
            "the clipboard is in use");
  }
  ~Clipboard() { CloseClipboard(); }
  Clipboard(const Clipboard&) = delete;
  Clipboard& operator=(const Clipboard&) = delete;
};

}  // namespace

std::string Utf8(std::wstring_view text) {
  const int length = static_cast<int>(text.size());
  const int size = WideCharToMultiByte(CP_UTF8, 0, text.data(), length, nullptr,
                                       0, nullptr, nullptr);
  std::string utf8(size, '\0');
  WideCharToMultiByte(CP_UTF8, 0, text.data(), length, utf8.data(), size,
                      nullptr, nullptr);
  return utf8;
}

bool WaitUntil(const std::function<bool()>& condition,
               std::chrono::milliseconds timeout) {
  const auto deadline = std::chrono::steady_clock::now() + timeout;
  while (true) {
    DispatchPendingMessages();
    if (condition()) return true;
    if (std::chrono::steady_clock::now() >= deadline) return false;
    MsgWaitForMultipleObjects(0, nullptr, FALSE, 5, QS_ALLINPUT);
  }
}

void Require(const std::function<bool()>& condition, const std::string& what,
             std::chrono::milliseconds timeout) {
  if (!WaitUntil(condition, timeout)) throw Failure(what);
}

std::wstring TextOf(HWND window) {
  DWORD_PTR length = 0;
  SendMessageTimeoutW(window, WM_GETTEXTLENGTH, 0, 0, SMTO_ABORTIFHUNG,
                      kMessageTimeoutMs, &length);
  std::wstring text(length + 1, L'\0');
  DWORD_PTR copied = 0;
  SendMessageTimeoutW(window, WM_GETTEXT, text.size(),
                      reinterpret_cast<LPARAM>(text.data()), SMTO_ABORTIFHUNG,
                      kMessageTimeoutMs, &copied);
  text.resize(copied);
  return text;
}

std::wstring ClipboardText() {
  Clipboard clipboard;
  const HANDLE data = GetClipboardData(CF_UNICODETEXT);
  if (!data) return {};
  const std::wstring text = static_cast<const wchar_t*>(GlobalLock(data));
  GlobalUnlock(data);
  return text;
}

void SetClipboardText(const std::wstring& text) {
  Clipboard clipboard;
  const size_t bytes = (text.size() + 1) * sizeof(wchar_t);
  const HGLOBAL data = GlobalAlloc(GMEM_MOVEABLE, bytes);
  std::memcpy(GlobalLock(data), text.c_str(), bytes);
  GlobalUnlock(data);
  EmptyClipboard();
  SetClipboardData(CF_UNICODETEXT, data);
}

void BringToForeground(HWND window) {
  Require(
      [window] {
        SetForegroundWindow(window);
        return GetForegroundWindow() == window;
      },
      "the window did not come to the foreground");
}

void EndCompositionAsHost(HWND window) {
  const HIMC context = ImmGetContext(window);
  if (!context) throw Failure("the edit control has no input context");
  ImmNotifyIME(context, NI_COMPOSITIONSTR, CPS_COMPLETE, 0);
  ImmReleaseContext(window, context);
}

HWND OpenHomeWindow() {
  ImmDisableIME(GetCurrentThreadId());
  const HWND home =
      CreateWindowExW(WS_EX_TOPMOST, L"STATIC", L"typing test",
                      WS_OVERLAPPEDWINDOW | WS_VISIBLE, 80, 80, 700, 480,
                      nullptr, nullptr, nullptr, nullptr);
  BringToForeground(home);
  // A program that a test starts takes the foreground, and Windows would not
  // let this process take it back before it has received input.
  if (!SystemParametersInfoW(SPI_SETFOREGROUNDLOCKTIMEOUT, 0, nullptr, 0)) {
    throw Failure("cannot lift the foreground lock");
  }
  return home;
}

bool HasTextService(DWORD processId) {
  const HANDLE process = OpenProcess(
      PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, FALSE, processId);
  if (!process) return false;
  std::vector<HMODULE> modules(1024);
  DWORD bytes = 0;
  bool found = false;
  if (EnumProcessModulesEx(process, modules.data(),
                           static_cast<DWORD>(modules.size() * sizeof(HMODULE)),
                           &bytes, LIST_MODULES_ALL)) {
    modules.resize(std::min(modules.size(), bytes / sizeof(HMODULE)));
    for (const HMODULE module : modules) {
      wchar_t name[MAX_PATH] = {};
      GetModuleBaseNameW(process, module, name, MAX_PATH);
      found = found || std::wstring_view(name).starts_with(L"McBopomofoTIP");
    }
  }
  CloseHandle(process);
  return found;
}

Program::Program(std::wstring commandLine)
    : job_(CreateJobObjectW(nullptr, nullptr)) {
  JOBOBJECT_EXTENDED_LIMIT_INFORMATION limits = {};
  limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
  SetInformationJobObject(job_, JobObjectExtendedLimitInformation, &limits,
                          sizeof(limits));
  STARTUPINFOW startup = {sizeof(startup)};
  PROCESS_INFORMATION process = {};
  if (!CreateProcessW(nullptr, commandLine.data(), nullptr, nullptr, FALSE,
                      CREATE_SUSPENDED, nullptr, nullptr, &startup, &process)) {
    CloseHandle(job_);
    throw Failure("cannot start " + Utf8(commandLine));
  }
  AssignProcessToJobObject(job_, process.hProcess);
  ResumeThread(process.hThread);
  id_ = process.dwProcessId;
  CloseHandle(process.hThread);
  CloseHandle(process.hProcess);
}

Program::~Program() { CloseHandle(job_); }

}  // namespace typing_test
