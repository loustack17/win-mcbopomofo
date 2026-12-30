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

#pragma once

#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <atomic>
#include <functional>
#include <memory>
#include <mutex>
#include <string>

namespace McBopomofo {
namespace IPC {

struct HandleCloser {
  void operator()(HANDLE handle) const { CloseHandle(handle); }
};
using UniqueHandle = std::unique_ptr<void, HandleCloser>;

// Serves one request and its reply for each connection, one at a time, on a
// thread of its own.
class NamedPipeServer {
 public:
  using MessageCallback = std::function<std::string(const std::string&)>;

  NamedPipeServer(const std::string& pipeName, MessageCallback callback);
  ~NamedPipeServer();

  // Clients can connect as soon as this returns.
  void Start();
  // Returns after the request being served, if any, has been handled.
  void Stop();

 private:
  void ServerLoop();
  void Serve(HANDLE pipe);
  std::string Respond(const std::string& request);
  void CancelPipeOperation();

  std::string pipeName_;
  MessageCallback callback_;
  std::mutex callbackMutex_;
  UniqueHandle listening_;
  HANDLE hThread_;
  std::atomic<bool> running_;
};

class NamedPipeClient {
 public:
  NamedPipeClient(const std::string& pipeName);
  ~NamedPipeClient();

  bool Call(const std::string& request, std::string& response);

 private:
  std::string pipeName_;
};

}  // namespace IPC
}  // namespace McBopomofo
