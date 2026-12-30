#pragma once

#include <cstdint>
#include <optional>

namespace McBopomofo::TSF {

// Limits how often the server is asked while the user interface of a host
// waits. The caller supplies the time in milliseconds.
class QueryInterval {
 public:
  bool isOver(uint64_t now) const {
    return !start_ || now - *start_ >= kLengthMs;
  }

  void restart(uint64_t now) { start_ = now; }

 private:
  static constexpr uint64_t kLengthMs = 1000;
  std::optional<uint64_t> start_;
};

}  // namespace McBopomofo::TSF
