#include "InputMethod.h"

#include <msctf.h>
// Needs msctf.h.
#include <ctfutb.h>
#include <shlobj.h>
#include <tlhelp32.h>
#include <windows.h>

#include <cctype>
#include <filesystem>
#include <fstream>

#include "Desktop.h"
#include "Ipc.h"
#include "NamedPipe.h"

namespace typing_test {

namespace {

constexpr CLSID kTextService = {
    0x8c9d652a,
    0x9b99,
    0x4b77,
    {0xba, 0x9a, 0x3b, 0xf, 0x76, 0x92, 0x3b, 0x7b}};
constexpr GUID kProfile = {0xa3668853,
                           0x2ed4,
                           0x4d4b,
                           {0xa9, 0x51, 0xde, 0x1c, 0x8b, 0x4c, 0xa, 0x29}};
constexpr LANGID kTraditionalChinese = 0x0404;
constexpr wchar_t kServerName[] = L"McBopomofoServer_x64.exe";
// CMD_TOGGLE_SETTING of half-width punctuation, spelled as it travels.
constexpr char kToggleHalfWidthPunctuation[] = "9\n1\n";
// No process and thread id combine to this.
constexpr uint64_t kAnotherProgram = 1;

McBopomofo::IPC::StateUpdatePayload AskServer(const std::string& request) {
  McBopomofo::IPC::NamedPipeClient client(McBopomofo::IPC::PIPE_NAME);
  std::string reply;
  McBopomofo::IPC::StateUpdatePayload state;
  if (!client.Call(request, reply) ||
      !McBopomofo::IPC::DeserializeStateUpdate(reply, state)) {
    throw Failure("the server did not answer");
  }
  return state;
}

void Kill(DWORD processId) {
  const HANDLE process =
      OpenProcess(PROCESS_TERMINATE | SYNCHRONIZE, FALSE, processId);
  if (!process) return;
  TerminateProcess(process, 0);
  WaitForSingleObject(process, INFINITE);
  CloseHandle(process);
}

std::wstring ServerCommandLine() {
  wchar_t command[MAX_PATH + 2] = {};
  DWORD bytes = sizeof(command);
  if (RegGetValueW(HKEY_CURRENT_USER,
                   L"Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                   L"Win-McBopomofo-Server", RRF_RT_REG_SZ, nullptr, command,
                   &bytes) != ERROR_SUCCESS) {
    throw Failure("the input method is not installed");
  }
  return command;
}

std::filesystem::path UserDirectory() {
  PWSTR roaming = nullptr;
  SHGetKnownFolderPath(FOLDERID_RoamingAppData, 0, nullptr, &roaming);
  const std::filesystem::path directory =
      std::filesystem::path(roaming) / L"WinMcBopomofo";
  CoTaskMemFree(roaming);
  return directory;
}

ITfLangBarItemMgr* OpenLanguageBar() {
  using Create = HRESULT(WINAPI*)(ITfLangBarItemMgr**);
  static const auto create = reinterpret_cast<Create>(reinterpret_cast<void*>(
      GetProcAddress(LoadLibraryW(L"msctf.dll"), "TF_CreateLangBarItemMgr")));
  ITfLangBarItemMgr* languageBar = nullptr;
  if (!create || FAILED(create(&languageBar))) {
    throw Failure("cannot reach the language bar");
  }
  return languageBar;
}

void RequireServerListening() {
  Require([] { return WaitNamedPipeA(McBopomofo::IPC::PIPE_NAME, 1) != FALSE; },
          "the server does not listen on its pipe");
}

void StartServer() {
  std::wstring command = ServerCommandLine();
  STARTUPINFOW startup = {sizeof(startup)};
  PROCESS_INFORMATION process = {};
  if (!CreateProcessW(nullptr, command.data(), nullptr, nullptr, FALSE, 0,
                      nullptr, nullptr, &startup, &process)) {
    throw Failure("cannot start the server");
  }
  CloseHandle(process.hThread);
  CloseHandle(process.hProcess);
  RequireServerListening();
}

}  // namespace

void StopServer() {
  const HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
  PROCESSENTRY32W entry = {sizeof(entry)};
  for (BOOL more = Process32FirstW(snapshot, &entry); more;
       more = Process32NextW(snapshot, &entry)) {
    if (std::wstring_view(entry.szExeFile) == kServerName) {
      Kill(entry.th32ProcessID);
    }
  }
  CloseHandle(snapshot);
}

void RestartServer() {
  StopServer();
  StartServer();
}

void ResetInputMethod(const std::string& settings) {
  StopServer();
  const std::filesystem::path directory = UserDirectory();
  std::filesystem::remove_all(directory);
  std::filesystem::create_directories(directory);
  if (!settings.empty()) {
    std::ofstream(directory / L"mcbopomofo.ini") << "[General]\n" << settings;
  }
  StartServer();
}

void ActivateInputMethod() {
  ITfInputProcessorProfileMgr* profiles = nullptr;
  if (FAILED(CoCreateInstance(CLSID_TF_InputProcessorProfiles, nullptr,
                              CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&profiles)))) {
    throw Failure("cannot reach the input method profiles");
  }
  const auto isActive = [profiles] {
    TF_INPUTPROCESSORPROFILE active = {};
    return SUCCEEDED(
               profiles->GetActiveProfile(GUID_TFCAT_TIP_KEYBOARD, &active)) &&
           IsEqualGUID(active.clsid, kTextService);
  };
  // A language list that was just set takes a while to apply.
  const bool activated = WaitUntil([&] {
    if (isActive()) return true;
    profiles->ActivateProfile(TF_PROFILETYPE_INPUTPROCESSOR,
                              kTraditionalChinese, kTextService, kProfile,
                              nullptr,
                              TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE |
                                  TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE);
    return isActive();
  });
  profiles->Release();
  if (!activated) throw Failure("the input method did not become active");
}

bool Is32BitTextServiceRegistered() {
  return RegGetValueW(
             HKEY_LOCAL_MACHINE,
             L"SOFTWARE\\Classes\\CLSID\\{8C9D652A-9B99-4B77-BA9A-3B0F76923B7B}"
             L"\\InProcServer32",
             nullptr, RRF_RT_REG_SZ | RRF_SUBKEY_WOW6432KEY, nullptr, nullptr,
             nullptr) == ERROR_SUCCESS;
}

McBopomofo::IPC::StateUpdatePayload TypeAsAnotherProgram(char character) {
  McBopomofo::IPC::KeyEventPayload key{};
  key.vk = std::toupper(character);
  key.ascii = character;
  key.clientId = kAnotherProgram;
  return AskServer(McBopomofo::IPC::SerializeKeyEvent(key));
}

McBopomofo::IPC::StateUpdatePayload SelectAsAnotherProgram(int index) {
  return AskServer(
      McBopomofo::IPC::SerializeSelectCandidate({index, kAnotherProgram}));
}

McBopomofo::IPC::StateUpdatePayload ResetAsAnotherProgram() {
  return AskServer(McBopomofo::IPC::SerializeReset({kAnotherProgram}));
}

void ToggleHalfWidthPunctuationAsAnotherProgram() {
  McBopomofo::IPC::NamedPipeClient client(McBopomofo::IPC::PIPE_NAME);
  std::string reply;
  if (!client.Call(kToggleHalfWidthPunctuation, reply)) {
    throw Failure("the server did not answer");
  }
}

std::vector<std::string> SettingsFileLines() {
  std::ifstream file(UserDirectory() / L"mcbopomofo.ini");
  std::vector<std::string> lines;
  for (std::string line; std::getline(file, line);) lines.push_back(line);
  return lines;
}

LanguageBarButton::LanguageBarButton(const GUID& item) {
  ITfLangBarItemMgr* languageBar = OpenLanguageBar();
  // The text service adds its items when it starts on this thread.
  const bool found = WaitUntil([&] {
    ITfLangBarItem* added = nullptr;
    if (languageBar->GetItem(item, &added) != S_OK || !added) return false;
    added->QueryInterface(IID_PPV_ARGS(&button_));
    added->Release();
    return button_ != nullptr;
  });
  languageBar->Release();
  if (!found) {
    throw Failure("the language bar button is not on this thread");
  }
}

LanguageBarButton::~LanguageBarButton() { button_->Release(); }

std::wstring LanguageBarButton::Label() {
  BSTR text = nullptr;
  if (FAILED(button_->GetText(&text)) || !text) {
    throw Failure("the language bar button has no label");
  }
  const std::wstring label = text;
  SysFreeString(text);
  return label;
}

void LanguageBarButton::SelectMenuItem(UINT id) {
  if (FAILED(button_->OnMenuSelect(id))) {
    throw Failure("the language bar menu item failed");
  }
}

ServerTraffic::ServerTraffic()
    : thread_([this] {
        McBopomofo::IPC::NamedPipeClient client(McBopomofo::IPC::PIPE_NAME);
        const std::string query = McBopomofo::IPC::SerializeGetSettings();
        std::string reply;
        while (!stopped_) client.Call(query, reply);
      }) {}

ServerTraffic::~ServerTraffic() {
  stopped_ = true;
  thread_.join();
}

}  // namespace typing_test
