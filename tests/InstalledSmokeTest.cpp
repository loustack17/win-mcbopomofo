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

// Types into the installed server through its named pipe, the way the text
// service does. Run by CI after installing the MSI; not part of CTest.

#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <ctime>
#include <string>
#include <thread>
#include <vector>

#include "Ipc.h"
#include "NamedPipe.h"

using namespace McBopomofo::IPC;

namespace {

enum ExitCode { kPassed, kServerUnreachable, kUnexpectedState, kTimedOut };

constexpr std::chrono::seconds kTimeout(90);

StateUpdatePayload Send(const std::string& request) {
  // The server creates the next pipe instance only after closing the previous
  // one. Waiting for it avoids sending a key twice.
  while (!WaitNamedPipeA(PIPE_NAME, 100)) {
    Sleep(20);
  }
  NamedPipeClient client(PIPE_NAME);
  std::string response;
  StateUpdatePayload state;
  if (!client.Call(request, response) ||
      !DeserializeStateUpdate(response, state)) {
    std::fprintf(stderr, "No valid reply from the server\n");
    std::exit(kServerUnreachable);
  }
  return state;
}

StateUpdatePayload Press(unsigned int vk, unsigned int ascii = 0) {
  KeyEventPayload key{};
  key.vk = vk;
  key.ascii = ascii;
  return Send(SerializeKeyEvent(key));
}

// Accepts lowercase letters, digits and spaces.
StateUpdatePayload Type(const std::string& keys) {
  StateUpdatePayload state;
  for (char c : keys) {
    state = Press(c >= 'a' && c <= 'z' ? c - 'a' + 'A' : c, c);
  }
  return state;
}

void Expect(const char* what, const std::string& actual,
            const std::string& expected) {
  if (actual != expected) {
    std::fprintf(stderr, "%s: expected '%s', got '%s'\n", what,
                 expected.c_str(), actual.c_str());
    std::exit(kUnexpectedState);
  }
}

std::string CurrentRocYear() {
  const std::time_t now = std::time(nullptr);
  const int year = std::localtime(&now)->tm_year + 1900;
  return "民國" + std::to_string(year - 1911) + "年";
}

}  // namespace

int main() {
  SetConsoleOutputCP(CP_UTF8);
  // A pipe call blocks for as long as the server does not answer.
  std::thread([] {
    std::this_thread::sleep_for(kTimeout);
    std::fprintf(stderr, "Timed out\n");
    std::_Exit(kTimedOut);
  }).detach();

  Send(SerializeReset());
  Expect("phonetic word", Type("su3cl3").composingBuffer, "你好");
  Expect("commit", Press(VK_RETURN).commitString, "你好");

  // The dictionary entry MACRO@DATE_TODAY_MEDIUM_ROC is expanded in Rust.
  // Typing expands the macro, and the year may change meanwhile.
  const std::string yearBefore = CurrentRocYear();
  Expect("macro word", Type("rup wu0 ").composingBuffer, "今天");
  const std::vector<std::string> candidates = Press(VK_DOWN).candidates;
  const std::string yearAfter = CurrentRocYear();
  bool hasRocDate = false;
  for (const std::string& candidate : candidates) {
    Expect("unexpanded macro", candidate.starts_with("MACRO@") ? candidate : "",
           "");
    hasRocDate = hasRocDate || candidate.starts_with(yearBefore) ||
                 candidate.starts_with(yearAfter);
  }
  Expect("ROC date candidate", hasRocDate ? "offered" : "missing", "offered");

  Send(SerializeReset());
  std::puts("Installed build smoke test passed");
  return kPassed;
}
