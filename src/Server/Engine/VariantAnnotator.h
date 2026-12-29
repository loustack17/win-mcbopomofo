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

#ifndef SRC_ENGINE_VARIANTANNOTATOR_H_
#define SRC_ENGINE_VARIANTANNOTATOR_H_

#include <cstddef>
#include <filesystem>
#include <memory>
#include <string>
#include <vector>

namespace McBopomofo {

class VariantAnnotator {
 public:
  VariantAnnotator();

  [[nodiscard]] bool loadPUAFile(const std::filesystem::path& bpmfvsPUAPath);

  [[nodiscard]] bool loadVariantsFile(
      const std::filesystem::path& bpmfvsVariantsPath);

  // The data is copied.
  void loadPUAMap(const char* data, size_t length);
  void loadVariantsMap(const char* data, size_t length);

  [[nodiscard]] bool loaded() const;

  struct Result {
    std::string annotatedString;

    bool hasVariantSelectors = false;

    bool hasPUACodePoints = false;
  };

  [[nodiscard]] Result annotateSingleCharacter(
      const std::string& value, const std::string& reading) const;

  struct CombinedResult {
    std::string annotatedString;

    // Where each annotation starts in annotatedString, in bytes, then its end.
    std::vector<size_t> accumulatedStringLength;

    bool hasVariantSelectors = false;

    bool hasPUACodePoints = false;
  };

  // The character and reading counts must match.
  [[nodiscard]] CombinedResult annotate(
      const std::vector<std::string>& values,
      const std::vector<std::string>& readings) const;

 private:
  struct Deleter {
    void operator()(void* annotator) const;
  };
  std::unique_ptr<void, Deleter> annotator_;
};

}  // namespace McBopomofo

#endif  // SRC_ENGINE_VARIANTANNOTATOR_H_
