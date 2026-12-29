// Based on Gramambular 2, Copyright (c) 2022 and onwards Lukhnos Liu, MIT
// License (see LICENSE.txt). Copyright (c) 2026 and onwards The McBopomofo
// Authors.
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
#include "ReadingGrid.h"

#include <utility>

#include "RustCore.h"

namespace McBopomofo {

namespace {

std::string ToString(McbUtf8Slice text) { return {text.data, text.length}; }

}  // namespace

Walk::Walk(void* handle) : handle_(handle, &mcb_walk_free) {
  mcb_walk_nodes(handle, {[](void* context, McbWalkedNode node) {
                            static_cast<std::vector<Node>*>(context)->push_back(
                                {ToString(node.reading), ToString(node.value),
                                 node.score, node.length, node.isOverridden});
                          },
                          &nodes_});
}

std::vector<Walk::Node>::const_iterator Walk::findNodeAt(
    size_t cursor, size_t* outCursorPastNode) const {
  if (nodes_.empty()) {
    return nodes_.cend();
  }
  const McbNodePosition position = mcb_walk_find_node(handle_.get(), cursor);
  if (!position.found) {
    return nodes_.cend();
  }
  if (outCursorPastNode != nullptr) {
    *outCursorPastNode = position.end;
  }
  return nodes_.cbegin() + static_cast<ptrdiff_t>(position.index);
}

void ReadingGrid::Deleter::operator()(void* grid) const { mcb_grid_free(grid); }

ReadingGrid::ReadingGrid(std::shared_ptr<McBopomofoLM> lm)
    : lm_(std::move(lm)), grid_(mcb_grid_new()) {}

void ReadingGrid::clear() { mcb_grid_clear(grid_.get()); }

size_t ReadingGrid::length() const { return mcb_grid_length(grid_.get()); }

size_t ReadingGrid::cursor() const { return mcb_grid_cursor(grid_.get()); }

void ReadingGrid::setCursor(size_t cursor) {
  mcb_grid_set_cursor(grid_.get(), cursor);
}

std::vector<std::string> ReadingGrid::readings() const {
  std::vector<std::string> readings;
  mcb_grid_readings(grid_.get(), AppendTo(readings));
  return readings;
}

bool ReadingGrid::insertReading(const std::string& reading) {
  return mcb_grid_insert_reading(grid_.get(), lm_->dictionary(),
                                 ToSlice(reading));
}

bool ReadingGrid::deleteReadingBeforeCursor() {
  return mcb_grid_delete_before_cursor(grid_.get(), lm_->dictionary());
}

bool ReadingGrid::deleteReadingAfterCursor() {
  return mcb_grid_delete_after_cursor(grid_.get(), lm_->dictionary());
}

std::vector<ReadingGrid::Candidate> ReadingGrid::candidatesAt(
    size_t position) const {
  std::vector<Candidate> candidates;
  mcb_grid_candidates(
      grid_.get(), position,
      {[](void* context, McbUtf8Slice reading, McbUtf8Slice value,
          McbUtf8Slice rawValue) {
         static_cast<std::vector<Candidate>*>(context)->push_back(
             {ToString(reading), ToString(value), ToString(rawValue)});
       },
       &candidates});
  return candidates;
}

bool ReadingGrid::overrideCandidate(size_t position, const Candidate& candidate,
                                    OverrideType type) {
  const McbOverrideKind kind = type == OverrideType::kOverrideValueWithHighScore
                                   ? kMcbOverrideWithHighScore
                                   : kMcbOverrideWithTopScore;
  return mcb_grid_override(grid_.get(), position, ToSlice(candidate.reading),
                           ToSlice(candidate.value), kind);
}

bool ReadingGrid::overrideCandidate(size_t position, const std::string& value,
                                    OverrideType type) {
  return overrideCandidate(position, Candidate{"", value, ""}, type);
}

Walk ReadingGrid::walk() const { return Walk(mcb_grid_walk(grid_.get())); }

void UserOverrideModel::Deleter::operator()(void* model) const {
  mcb_user_override_free(model);
}

UserOverrideModel::UserOverrideModel(size_t capacity, double halfLifeSeconds)
    : model_(mcb_user_override_new(capacity, halfLifeSeconds)) {}

void UserOverrideModel::observe(const Walk& walkBeforeUserOverride,
                                const Walk& walkAfterUserOverride,
                                size_t cursor, double timestamp) {
  if (walkBeforeUserOverride.nodes().empty() ||
      walkAfterUserOverride.nodes().empty()) {
    return;
  }
  mcb_user_override_observe(model_.get(), walkBeforeUserOverride.handle_.get(),
                            walkAfterUserOverride.handle_.get(), cursor,
                            timestamp);
}

UserOverrideModel::Suggestion UserOverrideModel::suggest(
    const Walk& currentWalk, size_t cursor, double timestamp) const {
  Suggestion suggestion;
  if (currentWalk.nodes().empty()) {
    return suggestion;
  }
  suggestion.forceHighScoreOverride =
      mcb_user_override_suggest(model_.get(), currentWalk.handle_.get(), cursor,
                                timestamp, AppendTo(suggestion.candidate)) ==
      kMcbSuggestWithHighScore;
  return suggestion;
}

}  // namespace McBopomofo
