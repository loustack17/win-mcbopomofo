#include <gtest/gtest.h>
#include <windows.h>

#include <atomic>
#include <chrono>
#include <string>
#include <thread>
#include <vector>

#include "NamedPipe.h"

using namespace McBopomofo::IPC;

namespace {

std::string PipeName(const std::string& test) {
  return "\\\\.\\pipe\\McBopomofo_" + test + "_" +
         std::to_string(GetCurrentProcessId());
}

std::string Echo(const std::string& request) { return "re: " + request; }

// Returns how many of the calls did not get their own reply.
int CountFailedCalls(const std::string& pipeName, const std::string& caller,
                     int calls) {
  NamedPipeClient client(pipeName);
  int failed = 0;
  for (int i = 0; i < calls; ++i) {
    const std::string request = caller + std::to_string(i);
    std::string response;
    if (!client.Call(request, response) || response != Echo(request)) {
      ++failed;
    }
  }
  return failed;
}

UniqueHandle OpenPipe(const std::string& pipeName) {
  HANDLE pipe = CreateFileA(pipeName.c_str(), GENERIC_READ | GENERIC_WRITE, 0,
                            nullptr, OPEN_EXISTING, 0, nullptr);
  return UniqueHandle(pipe == INVALID_HANDLE_VALUE ? nullptr : pipe);
}

}  // namespace

TEST(PipeTest, BasicCommunication) {
  // Convert string for CreateNamedPipeA
  std::string pipeNameA = "\\\\.\\pipe\\McBopomofo_Test_Pipe_" +
                          std::to_string(GetCurrentProcessId());

  NamedPipeServer server(pipeNameA, [](const std::string& request) {
    if (request == "hello") return "world";
    return "unknown";
  });

  server.Start();

  {
    NamedPipeClient client(pipeNameA);
    std::string response;
    bool success = client.Call("hello", response);

    EXPECT_TRUE(success);
    EXPECT_EQ(response, "world");
  }

  {
    NamedPipeClient client2(pipeNameA);
    std::string response2;
    bool success = client2.Call("test", response2);
    EXPECT_TRUE(success);
    EXPECT_EQ(response2, "unknown");
  }

  server.Stop();
}

TEST(PipeTest, CallsInQuickSuccessionAllSucceed) {
  const std::string pipeName = PipeName("Succession");
  NamedPipeServer server(pipeName, Echo);
  server.Start();

  EXPECT_EQ(CountFailedCalls(pipeName, "key", 2000), 0);
}

TEST(PipeTest, CallsFromSeveralThreadsAllSucceed) {
  const std::string pipeName = PipeName("Threads");
  NamedPipeServer server(pipeName, Echo);
  server.Start();

  std::vector<int> failed(8);
  std::vector<std::thread> clients;
  for (size_t i = 0; i < failed.size(); ++i) {
    clients.emplace_back([&, i] {
      failed[i] = CountFailedCalls(pipeName, std::to_string(i) + ":", 250);
    });
  }
  for (std::thread& client : clients) {
    client.join();
  }

  EXPECT_EQ(failed, std::vector<int>(failed.size(), 0));
}

TEST(PipeTest, MessagesOfAnyLengthArriveWhole) {
  const std::string pipeName = PipeName("Length");
  NamedPipeServer server(pipeName, Echo);
  server.Start();
  NamedPipeClient client(pipeName);

  for (const size_t length : {0, 4095, 4096, 4097, 8192, 1000000}) {
    const std::string request(length, 'a');
    std::string response;
    EXPECT_TRUE(client.Call(request, response)) << length;
    EXPECT_EQ(response, Echo(request)) << length;
  }
}

TEST(PipeTest, StopWaitsForTheRequestBeingHandled) {
  const std::string pipeName = PipeName("StopHandling");
  std::atomic<bool> started = false;
  std::atomic<bool> finished = false;
  NamedPipeServer server(pipeName, [&](const std::string& request) {
    started = true;
    Sleep(1500);
    finished = true;
    return request;
  });
  server.Start();
  std::thread client([&] { CountFailedCalls(pipeName, "key", 1); });
  while (!started) {
    Sleep(1);
  }

  server.Stop();

  EXPECT_TRUE(finished);
  client.join();
}

TEST(PipeTest, StopDoesNotWaitForASilentClient) {
  const std::string pipeName = PipeName("StopSilent");
  NamedPipeServer server(pipeName, Echo);
  server.Start();
  const UniqueHandle client = OpenPipe(pipeName);
  ASSERT_TRUE(client);
  Sleep(100);

  server.Stop();
}

TEST(PipeTest, StopDoesNotWaitForAnUnreadReply) {
  const std::string pipeName = PipeName("StopUnread");
  NamedPipeServer server(pipeName, Echo);
  server.Start();
  const UniqueHandle client = OpenPipe(pipeName);
  ASSERT_TRUE(client);
  DWORD written = 0;
  ASSERT_TRUE(WriteFile(client.get(), "key", 3, &written, nullptr));
  Sleep(100);

  server.Stop();
}

TEST(PipeTest, ClientFailureOnMissingServer) {
  std::string pipeNameA = "\\\\.\\pipe\\McBopomofo_NonExistent_Pipe_" +
                          std::to_string(GetCurrentProcessId());
  NamedPipeClient client(pipeNameA);
  std::string response;
  const auto start = std::chrono::steady_clock::now();
  bool success = client.Call("hello", response);
  EXPECT_FALSE(success);
  EXPECT_LT(std::chrono::steady_clock::now() - start,
            std::chrono::milliseconds(500));
}

TEST(PipeTest, ClientFailureOnServerDisconnect) {
  std::string pipeNameA = "\\\\.\\pipe\\McBopomofo_Disconnect_Pipe_" +
                          std::to_string(GetCurrentProcessId());

  // We'll use a raw handle to have more control
  HANDLE hPipe =
      CreateNamedPipeA(pipeNameA.c_str(), PIPE_ACCESS_DUPLEX,
                       PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT, 1,
                       4096, 4096, 0, NULL);

  ASSERT_NE(hPipe, INVALID_HANDLE_VALUE);

  std::thread serverThread([hPipe]() {
    if (ConnectNamedPipe(hPipe, NULL) ||
        GetLastError() == ERROR_PIPE_CONNECTED) {
      // Read the request but don't write anything, just disconnect
      char buffer[100];
      DWORD bytesRead;
      ReadFile(hPipe, buffer, sizeof(buffer), &bytesRead, NULL);
      DisconnectNamedPipe(hPipe);
    }
    CloseHandle(hPipe);
  });

  NamedPipeClient client(pipeNameA);
  std::string response;
  bool success = client.Call("hello", response);

  EXPECT_FALSE(success);

  serverThread.join();
}
