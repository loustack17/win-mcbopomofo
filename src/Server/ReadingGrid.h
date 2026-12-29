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
#ifndef SRC_READINGGRID_H_
#define SRC_READINGGRID_H_

#include <cstddef>
#include <memory>
#include <string>
#include <vector>

#include "McBopomofoLM.h"

namespace McBopomofo {

// The most likely words for the readings, as they were when the grid was
// walked.
class Walk {
 public:
  struct Node {
    std::string reading;
    std::string value;
    double score;   // The dictionary score of the value.
    size_t length;  // The number of readings.
    bool isOverridden;
  };

  Walk() = default;

  [[nodiscard]] const std::vector<Node>& nodes() const { return nodes_; }

  // Returns nodes().cend() for a cursor without a node. outCursorPastNode, the
  // cursor position right after the node, is only set for a found node.
  [[nodiscard]] std::vector<Node>::const_iterator findNodeAt(
      size_t cursor, size_t* outCursorPastNode = nullptr) const;

 private:
  friend class ReadingGrid;
  friend class UserOverrideModel;

  explicit Walk(void* handle);

  std::shared_ptr<void> handle_;
  std::vector<Node> nodes_;
};

// The readings being composed and the words the dictionary offers for them.
class ReadingGrid {
 public:
  struct Candidate {
    std::string reading;
    std::string value;
    std::string rawValue;
  };

  enum class OverrideType {
    kOverrideValueWithHighScore,
    kOverrideValueWithScoreFromTopUnigram,
  };

  explicit ReadingGrid(std::shared_ptr<McBopomofoLM> lm);

  void clear();

  [[nodiscard]] size_t length() const;
  [[nodiscard]] size_t cursor() const;
  void setCursor(size_t cursor);
  [[nodiscard]] std::vector<std::string> readings() const;

  bool insertReading(const std::string& reading);
  bool deleteReadingBeforeCursor();
  bool deleteReadingAfterCursor();

  [[nodiscard]] std::vector<Candidate> candidatesAt(size_t position) const;

  bool overrideCandidate(
      size_t position, const Candidate& candidate,
      OverrideType type = OverrideType::kOverrideValueWithHighScore);
  // Overrides whichever node at the position has the value.
  bool overrideCandidate(
      size_t position, const std::string& value,
      OverrideType type = OverrideType::kOverrideValueWithHighScore);

  [[nodiscard]] Walk walk() const;

 private:
  struct Deleter {
    void operator()(void* grid) const;
  };
  std::shared_ptr<McBopomofoLM> lm_;
  std::unique_ptr<void, Deleter> grid_;
};

// Remembers the candidates the user picked in their context.
class UserOverrideModel {
 public:
  struct Suggestion {
    std::string candidate;
    bool forceHighScoreOverride = false;

    [[nodiscard]] bool empty() const { return candidate.empty(); }
  };

  UserOverrideModel(size_t capacity, double halfLifeSeconds);

  void observe(const Walk& walkBeforeUserOverride,
               const Walk& walkAfterUserOverride, size_t cursor,
               double timestamp);

  [[nodiscard]] Suggestion suggest(const Walk& currentWalk, size_t cursor,
                                   double timestamp) const;

 private:
  struct Deleter {
    void operator()(void* model) const;
  };
  std::unique_ptr<void, Deleter> model_;
};

}  // namespace McBopomofo

#endif  // SRC_READINGGRID_H_
