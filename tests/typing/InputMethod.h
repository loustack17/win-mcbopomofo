#pragma once

#include <atomic>
#include <string>
#include <thread>

#include "Ipc.h"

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

// What the text service of another program sends and receives.
McBopomofo::IPC::StateUpdatePayload TypeAsAnotherProgram(char character);
// Sent when a candidate is clicked in that program.
McBopomofo::IPC::StateUpdatePayload SelectAsAnotherProgram(int index);
// Sent when that program loses the focus.
McBopomofo::IPC::StateUpdatePayload ResetAsAnotherProgram();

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
