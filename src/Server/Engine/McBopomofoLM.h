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

#ifndef SRC_ENGINE_MCBOPOMOFOLM_H_
#define SRC_ENGINE_MCBOPOMOFOLM_H_

#include <cstddef>
#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "AssociatedPhrasesV2.h"

namespace McBopomofo {

// The primary dictionary combined with the user's phrases, exclusions and
// replacements. It does not watch the user files: its owner reloads them.
class McBopomofoLM {
 public:
  struct Unigram {
    std::string value;
    double score = 0;  // Usually a log probability.
    std::string rawValue;
  };

  static constexpr double kUserUnigramScore = 0;

  McBopomofoLM();

  McBopomofoLM(const McBopomofoLM&) = delete;
  McBopomofoLM(McBopomofoLM&&) = delete;
  McBopomofoLM& operator=(const McBopomofoLM&) = delete;
  McBopomofoLM& operator=(McBopomofoLM&&) = delete;

  // A nullptr keeps the current data.
  void loadLanguageModel(const char* languageModelDataPath);
  void loadAssociatedPhrasesV2(const char* associatedPhrasesPath);

  bool isDataModelLoaded() const;

  // A nullptr unloads that file.
  void loadUserPhrases(const char* userPhrasesDataPath,
                       const char* excludedPhrasesDataPath);
  void loadPhraseReplacementMap(const char* phraseReplacementPath);

  std::vector<Unigram> getUnigrams(const std::string& key);

  bool hasUnigrams(const std::string& key);

  // The Rust dictionary, for the Rust functions that look words up.
  [[nodiscard]] const void* dictionary() const { return dictionary_.get(); }

  std::vector<AssociatedPhrasesV2::Phrase> findAssociatedPhrasesV2(
      const std::string& prefixValue,
      const std::vector<std::string>& prefixReadings) const;

  void setPhraseReplacementEnabled(bool enabled);
  bool phraseReplacementEnabled() const;

  void setExternalConverterEnabled(bool enabled);
  void setExternalConverter(
      std::function<std::string(const std::string&)> externalConverter);

  std::string convertMacro(const std::string& input) const;

  // The data is copied.
  void loadLanguageModel(const char* data, size_t length);
  void loadAssociatedPhrasesV2(const char* data, size_t length);
  void loadUserPhrases(const char* data, size_t length);
  void loadExcludedPhrases(const char* data, size_t length);
  void loadPhraseReplacementMap(const char* data, size_t length);

 private:
  struct Deleter {
    void operator()(void* dictionary) const;
  };
  std::unique_ptr<void, Deleter> dictionary_;
  std::function<std::string(const std::string&)> externalConverter_;
};

}  // namespace McBopomofo

#endif  // SRC_ENGINE_MCBOPOMOFOLM_H_
