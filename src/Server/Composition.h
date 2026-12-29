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
#ifndef SRC_COMPOSITION_H_
#define SRC_COMPOSITION_H_

#include <cstddef>
#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "InputState.h"
#include "KeyboardLayout.h"
#include "McBopomofoLM.h"
#include "RustCore.h"
#include "VariantAnnotator.h"

namespace McBopomofo {

// The text being composed: the unfinished reading, the readings around it, and
// the words they are read as. Positions and cursors count readings.
class Composition {
 public:
  using Candidate = InputStates::ChoosingCandidate::Candidate;

  struct Text {
    std::string text;
    size_t cursor = 0;  // In bytes.
    // The readings around a cursor that the text cannot show between them.
    std::optional<std::pair<std::string, std::string>> betweenReadings;
    // Set when some character is annotated.
    std::optional<McbAnnotationFlags> annotation;
  };

  struct Marking {
    std::string text;
    size_t cursor = 0;  // In bytes.
    std::string head;
    std::string marked;
    std::string tail;
    std::string reading;        // As a user phrase is stored.
    std::string spokenReading;  // As it is shown.
    McbMarkingStatus status = kMcbMarkingAddable;
    size_t readingLimit = 0;
  };

  struct Prefix {
    size_t position = 0;
    std::string reading;
    std::string value;
  };

  // The annotator may be null.
  Composition(std::shared_ptr<McBopomofoLM> lm,
              std::shared_ptr<VariantAnnotator> annotator);

  void setKeyboardLayout(KeyboardLayout layout);
  [[nodiscard]] KeyboardLayout keyboardLayout() const { return layout_; }
  void setSelectsAfterCursor(bool selectsAfterCursor);
  void setUsagePath(const std::filesystem::path& path);
  void setFontAnnotationEnabled(bool enabled) { annotationEnabled_ = enabled; }

  // The unfinished reading.
  [[nodiscard]] bool acceptsKey(char key) const;
  bool pushKey(char key);
  void backspaceReading();
  void clearReading();
  [[nodiscard]] McbReadingState readingState() const;

  // No readings, finished or not.
  [[nodiscard]] bool isEmpty() const;
  [[nodiscard]] size_t length() const;
  [[nodiscard]] size_t cursor() const;
  [[nodiscard]] size_t candidatePosition(size_t cursor) const;
  void clear();

  // Returns false, dropping the unfinished reading, when the dictionary has no
  // word for it.
  bool composeReading(bool applyMemory);
  void insert(const std::string& reading);
  void insertWithValue(const std::string& reading, const std::string& value);
  bool deleteReading(McbDeletion deletion);
  void deleteCandidateReading();

  void setCursor(size_t cursor);
  bool moveCursor(McbCursorMove movement);
  void stepBackToCandidates();

  [[nodiscard]] Text text() const;
  // Marks the readings between begin and the cursor.
  [[nodiscard]] Marking marking(size_t begin) const;
  [[nodiscard]] std::string output(McbOutputForm form) const;

  [[nodiscard]] std::vector<Candidate> candidates(bool orderedByUsage) const;
  // The cursor moves past the chosen word, or else to cursor.
  void choose(const Candidate& candidate, size_t cursor, bool movePastWord);
  void recordSelection(const Candidate& candidate);
  bool cycleCandidate(bool backwards, bool orderedByUsage);
  [[nodiscard]] bool hasAlternativesBeforeCursor(
      const std::string& reading) const;

  McbPrefixSearch findPrefixBeforeCursor(Prefix& prefix) const;
  // The associated phrases that begin with the prefix.
  [[nodiscard]] std::vector<Candidate> completions(
      const std::string& prefixReading, const std::string& prefixValue) const;
  // What follows the prefix in the associated phrases that begin with it.
  [[nodiscard]] std::vector<Candidate> completionEndings(
      const std::string& prefixReading, const std::string& prefixValue) const;
  void insertCompletion(size_t position, const std::string& prefixReading,
                        const std::string& prefixValue,
                        const Candidate& completion);

 private:
  [[nodiscard]] const void* annotator() const;

  struct Deleter {
    void operator()(void* composition) const;
  };
  std::shared_ptr<McBopomofoLM> lm_;
  std::shared_ptr<VariantAnnotator> annotator_;
  std::unique_ptr<void, Deleter> composition_;
  KeyboardLayout layout_ = KeyboardLayout::Standard;
  bool annotationEnabled_ = false;
};

}  // namespace McBopomofo

#endif  // SRC_COMPOSITION_H_
