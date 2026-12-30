// Copyright (c) 2022 and onwards The McBopomofo Authors.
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

#ifndef SRC_LOG_H_
#define SRC_LOG_H_

#include <sstream>
#include <string>

#include "RustCore.h"
#include "UTFHelper.h"

// The log itself is written in Rust.
namespace McBopomofo {

inline std::wstring GetLogFilePath() {
  std::string path;
  mcb_log_path(AppendTo(path));
  return Utf8ToUtf16(path);
}

inline bool ServerLoggingEnabled() { return mcb_log_is_enabled(); }

inline void SetServerLoggingEnabled(bool enabled) {
  mcb_log_set_enabled(enabled);
}

class LogMessageContext {
 public:
  explicit LogMessageContext(McbLogLevel level) : level_(level) {}
  ~LogMessageContext() { mcb_log_write(level_, ToSlice(stream_.str())); }

  template <typename T>
  LogMessageContext& operator<<(const T& value) {
    stream_ << value;
    return *this;
  }

  // Overload for stream manipulators like std::endl
  typedef std::ostream& (*OStreamManipulator)(std::ostream&);
  LogMessageContext& operator<<(OStreamManipulator manip) {
    stream_ << manip;
    return *this;
  }

 private:
  McbLogLevel level_;
  std::ostringstream stream_;
};

}  // namespace McBopomofo

// The message is only built while logging is on.
#define FCITX_MCBOPOMOFO_LOG(level)          \
  if (!::McBopomofo::ServerLoggingEnabled()) \
    ;                                        \
  else                                       \
  ::McBopomofo::LogMessageContext(level)
#define FCITX_MCBOPOMOFO_ERROR() FCITX_MCBOPOMOFO_LOG(kMcbLogError)
#define FCITX_MCBOPOMOFO_INFO() FCITX_MCBOPOMOFO_LOG(kMcbLogInfo)
#define FCITX_MCBOPOMOFO_WARN() FCITX_MCBOPOMOFO_LOG(kMcbLogWarn)
#define FCITX_MCBOPOMOFO_DEBUG() FCITX_MCBOPOMOFO_LOG(kMcbLogDebug)

#endif  // SRC_LOG_H_
