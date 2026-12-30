// Types with simulated key presses into real windows through the installed text
// service and compares the text that the windows end up with. Run by CI after
// installing the MSI; not part of CTest. It deletes the user data of the input
// method, so it runs only on a machine that may lose it.

#include <objbase.h>
#include <windows.h>

#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <string_view>
#include <thread>

#include "Desktop.h"
#include "InputMethod.h"
#include "Scenarios.h"

namespace {

using typing_test::Scenario;

constexpr std::chrono::minutes kDeadline(12);

// Each scenario runs on a thread of its own, which gets its own instance of
// the text service, switched on and with nothing composed.
bool Passes(const Scenario& scenario) {
  bool passed = false;
  std::atomic<bool> finished = false;
  std::thread thread([&] {
    CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    try {
      scenario.run();
      passed = true;
      std::printf("PASS %s\n", scenario.name.c_str());
    } catch (const std::exception& failure) {
      std::printf("FAIL %s\n     %s\n", scenario.name.c_str(), failure.what());
    }
    CoUninitialize();
    finished = true;
  });
  typing_test::WaitUntil([&] { return finished.load(); }, kDeadline);
  thread.join();
  return passed;
}

void GiveUpAfterDeadline() {
  std::thread([] {
    std::this_thread::sleep_for(kDeadline);
    std::puts("FAIL timed out");
    std::_Exit(EXIT_FAILURE);
  }).detach();
}

int Run(std::string_view selected) {
  LoadLibraryW(L"msftedit.dll");

  const HWND home = typing_test::OpenHomeWindow();
  int failures = 0;
  int runs = 0;
  for (const Scenario& scenario : typing_test::AllScenarios()) {
    if (scenario.name.find(selected) == std::string::npos) continue;
    typing_test::BringToForeground(home);
    ++runs;
    failures += Passes(scenario) ? 0 : 1;
  }
  typing_test::StopServer();
  std::printf("%d scenarios, %d failed\n", runs, failures);
  return runs > 0 && failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
}

}  // namespace

int main(int argc, char** argv) {
  std::setvbuf(stdout, nullptr, _IONBF, 0);
  SetConsoleOutputCP(CP_UTF8);
  if (argc < 2 || argc > 3 ||
      std::string_view(argv[1]) != "--delete-user-data") {
    std::puts("usage: TypingTest --delete-user-data [part of a scenario name]");
    return EXIT_FAILURE;
  }
  const std::string_view selected = argc == 3 ? argv[2] : "";
  GiveUpAfterDeadline();
  try {
    return Run(selected);
  } catch (const std::exception& failure) {
    std::printf("FAIL %s\n", failure.what());
    return EXIT_FAILURE;
  }
}
