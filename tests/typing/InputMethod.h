#pragma once

#include <windows.h>

#include <atomic>
#include <string>
#include <thread>
#include <vector>

#include "Ipc.h"

struct ITfLangBarItemButton;

namespace typing_test {

// The installed input method on a machine whose user data may be thrown away.

// Stops the server, deletes the user phrases, counts and settings, and starts
// the server with the given lines of the [General] section.
void ResetInputMethod(const std::string& settings = {});

// Starts the server again with the user data as it is.
void RestartServer();

void StopServer();

// Makes the programs of this session type with the input method, and waits
// until the calling thread does.
void ActivateInputMethod();

bool Is32BitTextServiceRegistered();

// The lines of the settings file, without their ends.
std::vector<std::string> SettingsFileLines();

// The items the text service adds to the language bar.
inline constexpr GUID kSwitchLanguageButton = {
    0x5C7D0E31,
    0x28C0,
    0x4D1F,
    {0xB3, 0xD5, 0x91, 0x6D, 0x57, 0xC9, 0x11, 0x7A}};
inline constexpr GUID kFullHalfButton = {
    0x94A7B3E2,
    0xD4F1,
    0x4F7A,
    {0x9A, 0x35, 0x28, 0x2C, 0x1F, 0x93, 0x68, 0x42}};
inline constexpr GUID kSettingsButton = {
    0x6B3E921C,
    0x1E4F,
    0x4B3A,
    {0x8D, 0x7E, 0x2C, 0x9A, 0x5F, 0x3B, 0x1D, 0x0E}};

// An item of the text service of the calling thread, used as the language bar
// uses it.
class LanguageBarButton {
 public:
  explicit LanguageBarButton(const GUID& item);
  ~LanguageBarButton();
  LanguageBarButton(const LanguageBarButton&) = delete;
  LanguageBarButton& operator=(const LanguageBarButton&) = delete;

  std::wstring Label();
  void SelectMenuItem(UINT id);

 private:
  ITfLangBarItemButton* button_ = nullptr;
};

// What the text service of another program sends and receives.
McBopomofo::IPC::StateUpdatePayload TypeAsAnotherProgram(char character);
// Sent when a candidate is clicked in that program.
McBopomofo::IPC::StateUpdatePayload SelectAsAnotherProgram(int index);
// Sent when that program loses the focus.
McBopomofo::IPC::StateUpdatePayload ResetAsAnotherProgram();
// Chosen in the language bar of that program.
void ToggleHalfWidthPunctuationAsAnotherProgram();

// Keeps querying the server, as the text service in other programs does, for as
// long as it lives.
class ServerTraffic {
 public:
  ServerTraffic();
  ~ServerTraffic();
  ServerTraffic(const ServerTraffic&) = delete;
  ServerTraffic& operator=(const ServerTraffic&) = delete;

 private:
  std::atomic<bool> stopped_ = false;
  std::thread thread_;
};

}  // namespace typing_test
