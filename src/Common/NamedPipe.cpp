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

#include "NamedPipe.h"

#include <sddl.h>

#include <iostream>
#include <optional>

namespace McBopomofo {
namespace IPC {

namespace {

constexpr DWORD kBufferSize = 4096;
// Any process may connect, so what it can make this one store is limited.
constexpr size_t kMaximumMessageSize = 1024 * 1024;
constexpr DWORD kConnectTimeoutMs = 1000;
constexpr DWORD kCreationRetryMs = 100;
constexpr DWORD kStopRetryMs = 10;

UniqueHandle Own(HANDLE handle) {
  return UniqueHandle(handle == INVALID_HANDLE_VALUE ? nullptr : handle);
}

// Grants access to everyone, including AppContainers (UWP): WD = Everyone,
// AC = All Application Packages, LW = Low Mandatory Level. Null, which means
// the default security, when the conversion fails. Never freed.
PSECURITY_DESCRIPTOR CreateSecurityDescriptor() {
  PSECURITY_DESCRIPTOR descriptor = nullptr;
  if (!ConvertStringSecurityDescriptorToSecurityDescriptorA(
          "D:(A;;GA;;;WD)(A;;GA;;;AC)S:(ML;;NW;;;LW)", SDDL_REVISION_1,
          &descriptor, nullptr)) {
    std::cerr << "SDDL conversion failed: " << GetLastError() << std::endl;
    return nullptr;
  }
  return descriptor;
}

UniqueHandle CreateInstance(const std::string& pipeName) {
  static const PSECURITY_DESCRIPTOR descriptor = CreateSecurityDescriptor();
  SECURITY_ATTRIBUTES attributes{sizeof(attributes), descriptor, FALSE};
  UniqueHandle pipe = Own(
      CreateNamedPipeA(pipeName.c_str(), PIPE_ACCESS_DUPLEX,
                       PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT,
                       PIPE_UNLIMITED_INSTANCES, kBufferSize, kBufferSize, 0,
                       descriptor ? &attributes : nullptr));
  if (!pipe) {
    std::cerr << "CreateNamedPipeA failed: " << GetLastError() << std::endl;
  }
  return pipe;
}

// Returns false when the client has already gone again.
bool AwaitClient(HANDLE pipe) {
  return ConnectNamedPipe(pipe, nullptr) ||
         GetLastError() == ERROR_PIPE_CONNECTED;
}

UniqueHandle Open(const std::string& pipeName) {
  return Own(CreateFileA(pipeName.c_str(), GENERIC_READ | GENERIC_WRITE, 0,
                         nullptr, OPEN_EXISTING, 0, nullptr));
}

// Waits while other clients hold every instance, but not for a server that is
// not there: the caller blocks the user interface of an application.
UniqueHandle Connect(const std::string& pipeName) {
  const ULONGLONG deadline = GetTickCount64() + kConnectTimeoutMs;
  for (;;) {
    UniqueHandle pipe = Open(pipeName);
    if (pipe || GetLastError() != ERROR_PIPE_BUSY) {
      return pipe;
    }
    const ULONGLONG now = GetTickCount64();
    if (now >= deadline ||
        !WaitNamedPipeA(pipeName.c_str(), static_cast<DWORD>(deadline - now))) {
      return nullptr;
    }
  }
}

bool UseMessageReadMode(HANDLE pipe) {
  DWORD mode = PIPE_READMODE_MESSAGE;
  return SetNamedPipeHandleState(pipe, &mode, nullptr, nullptr);
}

// Reads one whole message from a pipe in message read mode.
std::optional<std::string> ReadMessage(HANDLE pipe) {
  std::string message;
  char chunk[kBufferSize];
  DWORD length = 0;
  while (!ReadFile(pipe, chunk, sizeof(chunk), &length, nullptr)) {
    if (GetLastError() != ERROR_MORE_DATA ||
        message.size() + length > kMaximumMessageSize) {
      return std::nullopt;
    }
    message.append(chunk, length);
  }
  message.append(chunk, length);
  return message;
}

bool WriteMessage(HANDLE pipe, const std::string& message) {
  DWORD written = 0;
  return WriteFile(pipe, message.data(), static_cast<DWORD>(message.size()),
                   &written, nullptr);
}

}  // namespace

// --- NamedPipeServer ---

NamedPipeServer::NamedPipeServer(const std::string& pipeName,
                                 MessageCallback callback)
    : pipeName_(pipeName),
      callback_(std::move(callback)),
      hThread_(nullptr),
      running_(false) {}

NamedPipeServer::~NamedPipeServer() { Stop(); }

void NamedPipeServer::Start() {
  if (running_) return;
  running_ = true;
  listening_ = CreateInstance(pipeName_);
  hThread_ = CreateThread(
      nullptr, 0,
      [](LPVOID param) -> DWORD {
        auto* server = static_cast<NamedPipeServer*>(param);
        server->ServerLoop();
        return 0;
      },
      this, 0, nullptr);
}

void NamedPipeServer::Stop() {
  running_ = false;
  if (hThread_) {
    while (WaitForSingleObject(hThread_, kStopRetryMs) == WAIT_TIMEOUT) {
      CancelPipeOperation();
    }
    CloseHandle(hThread_);
    hThread_ = nullptr;
  }
}

// A client that stays silent would keep the thread waiting. The callback is
// never interrupted, because it may be writing files.
void NamedPipeServer::CancelPipeOperation() {
  const std::unique_lock<std::mutex> lock(callbackMutex_, std::try_to_lock);
  if (lock) {
    CancelSynchronousIo(hThread_);
  }
}

void NamedPipeServer::ServerLoop() {
  while (running_) {
    if (!listening_) {
      Sleep(kCreationRetryMs);
      listening_ = CreateInstance(pipeName_);
      continue;
    }

    const bool connected = AwaitClient(listening_.get());
    // The next instance has to exist before this client is served, so that
    // other clients never find that there is none.
    UniqueHandle next = CreateInstance(pipeName_);
    if (connected && running_) {
      Serve(listening_.get());
    }
    DisconnectNamedPipe(listening_.get());
    // Without a next instance, this one listens again.
    if (next) {
      listening_ = std::move(next);
    }
  }
  listening_.reset();
}

void NamedPipeServer::Serve(HANDLE pipe) {
  const std::optional<std::string> request = ReadMessage(pipe);
  if (request && WriteMessage(pipe, Respond(*request))) {
    FlushFileBuffers(pipe);
  }
}

std::string NamedPipeServer::Respond(const std::string& request) {
  const std::lock_guard<std::mutex> lock(callbackMutex_);
  return callback_(request);
}

// --- NamedPipeClient ---

NamedPipeClient::NamedPipeClient(const std::string& pipeName)
    : pipeName_(pipeName) {}

NamedPipeClient::~NamedPipeClient() {}

bool NamedPipeClient::Call(const std::string& request, std::string& response) {
  const UniqueHandle pipe = Connect(pipeName_);
  if (!pipe || !UseMessageReadMode(pipe.get()) ||
      !WriteMessage(pipe.get(), request)) {
    return false;
  }
  std::optional<std::string> reply = ReadMessage(pipe.get());
  if (!reply) {
    return false;
  }
  response = std::move(*reply);
  return true;
}

}  // namespace IPC
}  // namespace McBopomofo
