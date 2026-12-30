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

#include "CompositionOwner.h"

#include <algorithm>

namespace McBopomofo {

CompositionOwner::CompositionOwner(IPC::StateUpdatePayload& shown,
                                   Controller controller)
    : shown_(shown), controller_(std::move(controller)) {}

CompositionOwner::Reply CompositionOwner::press(
    const IPC::KeyEventPayload& key) {
  handOver(key.clientId);
  shown_.consumed = controller_.press(key);
  return replyWithShownState(key.clientId);
}

CompositionOwner::Reply CompositionOwner::select(
    const IPC::SelectCandidatePayload& selection) {
  // Another client has no list of its own to select from.
  if (selection.clientId != owner_) {
    return replyWithoutTouching(selection.clientId);
  }
  shown_.commitString.clear();
  controller_.select(selection.index);
  shown_.consumed = true;
  return replyWithShownState(selection.clientId);
}

CompositionOwner::Reply CompositionOwner::reset(
    const IPC::ResetPayload& reset) {
  if (reset.clientId != owner_) {
    return replyWithoutTouching(reset.clientId);
  }
  shown_.commitString.clear();
  controller_.reset();
  shown_.consumed = true;
  return replyWithShownState(reset.clientId);
}

bool CompositionOwner::isComposing() const {
  return !shown_.composingBuffer.empty() || !shown_.candidates.empty();
}

void CompositionOwner::handOver(uint64_t clientId) {
  shown_.commitString.clear();
  if (clientId != owner_ && isComposing()) {
    controller_.reset();
    keepText(owner_, std::exchange(shown_.commitString, {}));
  }
  owner_ = clientId;
}

CompositionOwner::Reply CompositionOwner::replyWithShownState(
    uint64_t clientId) {
  Reply reply{shown_};
  reply.state.commitString.insert(0, takeKeptText(clientId));
  return reply;
}

CompositionOwner::Reply CompositionOwner::replyWithoutTouching(
    uint64_t clientId) {
  Reply reply;
  reply.state.consumed = true;
  reply.state.commitString = takeKeptText(clientId);
  reply.updatesPopup = false;
  return reply;
}

void CompositionOwner::keepText(uint64_t clientId, std::string text) {
  if (text.empty()) {
    return;
  }
  keptTexts_.emplace_back(clientId, std::move(text));
  if (keptTexts_.size() > kMaxKeptTexts) {
    keptTexts_.pop_front();
  }
}

std::string CompositionOwner::takeKeptText(uint64_t clientId) {
  const auto kept = std::find_if(
      keptTexts_.begin(), keptTexts_.end(),
      [clientId](const auto& entry) { return entry.first == clientId; });
  if (kept == keptTexts_.end()) {
    return {};
  }
  std::string text = std::move(kept->second);
  keptTexts_.erase(kept);
  return text;
}

}  // namespace McBopomofo
