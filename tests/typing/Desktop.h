#pragma once

#include <windows.h>

#include <chrono>
#include <functional>
#include <stdexcept>
#include <string>
#include <string_view>

namespace typing_test {

struct Failure : std::runtime_error {
  using std::runtime_error::runtime_error;
};

constexpr std::chrono::seconds kPatience(15);

std::string Utf8(std::wstring_view text);

// Waits while dispatching the messages of this thread.
bool WaitUntil(const std::function<bool()>& condition,
               std::chrono::milliseconds timeout = kPatience);
void Require(const std::function<bool()>& condition, const std::string& what,
             std::chrono::milliseconds timeout = kPatience);

std::wstring TextOf(HWND window);
std::wstring ClipboardText();
void SetClipboardText(const std::wstring& text);

void BringToForeground(HWND window);

// Ends what is being composed in a window of this thread without moving the
// focus, as a host does on a click in the same edit control.
void EndCompositionAsHost(HWND window);

// A window to hold the foreground between scenarios. Another program that lost
// it would reset the server, which all programs share, while the next scenario
// types. The calling thread gets no text service, so it never resets the
// server.
HWND OpenHomeWindow();

bool HasTextService(DWORD processId);

// A program that is closed, along with what it started, when this goes away.
class Program {
 public:
  explicit Program(std::wstring commandLine);
  ~Program();
  Program(const Program&) = delete;
  Program& operator=(const Program&) = delete;

  DWORD id() const { return id_; }

 private:
  HANDLE job_;
  DWORD id_ = 0;
};

}  // namespace typing_test
