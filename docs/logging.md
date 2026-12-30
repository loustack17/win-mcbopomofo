# Win-McBopomofo Logging Guidelines

## 1. Overview

Win-McBopomofo provides a lightweight, thread-safe, stream-based logging mechanism. The logging system is primarily designed for the Server process (Input Method Core Engine) to facilitate debugging, track IPC messages, and record runtime errors.

## 2. Log File Location

The log file is written to the user's temporary directory.

- **Path**: `%TEMP%\mcbopomofo_server.log`
- **Resolution**: The temporary directory of the process combined with `mcbopomofo_server.log`. A file that reaches 10 MiB is renamed to `.1`, and up to three such files are kept.

*Note: Since the server runs in the background and is often launched via COM/TSF, writing to the temporary directory ensures that the process always has the necessary write permissions.*

## 3. Log Format

Each log entry follows this structure:

```text
[<ProcessId>][+<MillisecondsSinceFirstMessage>ms] [<LEVEL>] <Message>
```

**Example:**

```text
[14820][+0ms] [INFO] IPC Recv: VK=65, ASCII=97
[14820][+12ms] [ERROR] Failed to load language model.
```

## 4. Usage

In C++, include the header `src/Server/Log.h` and use one of the provided macros. They give a context object that overrides the `<<` operator, allowing standard C++ stream manipulation. The message is only built while logging is on. Rust code uses `log::info` and `log::warn` from `rust/src/log.rs`.

### Available Macros

The macros retain the `FCITX_MCBOPOMOFO_` prefix, reflecting the project's historical roots.

- `FCITX_MCBOPOMOFO_ERROR()`: For critical failures and exceptions.
- `FCITX_MCBOPOMOFO_WARN()`: For non-critical issues or unexpected states.
- `FCITX_MCBOPOMOFO_INFO()`: For general information (e.g., IPC connections, state changes).
- `FCITX_MCBOPOMOFO_DEBUG()`: For verbose diagnostic information.

### Examples

```cpp
#include "Log.h"

// Basic logging
FCITX_MCBOPOMOFO_INFO() << "Server started successfully.";

// Logging with variables
int vkCode = 65;
FCITX_MCBOPOMOFO_DEBUG() << "Received virtual key code: " << vkCode;

// Logging errors
if (!fileLoaded) {
    FCITX_MCBOPOMOFO_ERROR() << "Failed to load configuration from path: " << configPath;
}
```

## 5. Controlling Logging State

Logging is off until enabled, by `[Server] LoggingEnabled=1` in `mcbopomofo.ini` or the tray menu. It can be switched at runtime.

The following functions are available in the `McBopomofo` namespace:

- `bool ServerLoggingEnabled()`: Returns the current logging state.
- `void SetServerLoggingEnabled(bool enabled)`: Sets the logging state (thread safe).

## 6. Tracing Logs in a Terminal

Because the server runs in the background and does not have a console window attached, the best way to view logs in real-time is to trace the log file using a terminal.

Open PowerShell and use the `Get-Content` cmdlet with the `-Wait` (and `-Tail`) parameters to stream the log file as it updates:

```powershell
Get-Content -Path $env:TEMP\mcbopomofo_server.log -Wait -Tail 20
```

*Tip: Press `Ctrl + C` to stop tracing. This is extremely useful for monitoring IPC events and key handling as you type in the target application.*

## 7. Implementation Details

- **Writer**: `rust/src/log.rs`
- **C++ header**: `src/Server/Log.h`
- **Mechanism**: The macro instantiates a temporary `LogMessageContext` object, which collects what is streamed into it in a `std::ostringstream`. Its destructor passes the message to Rust, which opens the file in append mode, writes one line and closes the file. A log that cannot be written is ignored.
