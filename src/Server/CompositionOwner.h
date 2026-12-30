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

#include <cstdint>
#include <deque>
#include <functional>
#include <string>
#include <utility>

#include "Ipc.h"

namespace McBopomofo {

// The server has one composing state for all clients. This keeps track of the
// client it belongs to, and gives no other client its text.
class CompositionOwner {
 public:
  struct Controller {
    // Returns whether the key was consumed.
    std::function<bool(const IPC::KeyEventPayload&)> press;
    std::function<void(int index)> select;
    std::function<void()> reset;
  };

  struct Reply {
    IPC::StateUpdatePayload state;
    // Whether the shown state may have changed, and with it the popup.
    bool updatesPopup = true;
  };

  // shown is the state that the controller writes into.
  CompositionOwner(IPC::StateUpdatePayload& shown, Controller controller);

  Reply press(const IPC::KeyEventPayload& key);
  Reply select(const IPC::SelectCandidatePayload& selection);
  Reply reset(const IPC::ResetPayload& reset);

 private:
  static constexpr std::size_t kMaxKeptTexts = 16;

  bool isComposing() const;
  void handOver(uint64_t clientId);
  Reply replyWithShownState(uint64_t clientId);
  Reply replyWithoutTouching(uint64_t clientId);
  void keepText(uint64_t clientId, std::string text);
  std::string takeKeptText(uint64_t clientId);

  IPC::StateUpdatePayload& shown_;
  Controller controller_;
  uint64_t owner_ = 0;
  // Texts finished for clients that have not asked for them yet, oldest first.
  std::deque<std::pair<uint64_t, std::string>> keptTexts_;
};

}  // namespace McBopomofo
