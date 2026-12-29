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
#include "gramambular2/language_model.h"

namespace McBopomofo {

// The input method's language model: the primary dictionary combined with the
// user's phrases, exclusions and replacements. The work is done in Rust
// (rust/src/dictionary.rs).
//
// McBopomofoLM does not watch the user files. Its owner tells it to reload
// them.
class McBopomofoLM : public Formosa::Gramambular2::LanguageModel {
 public:
  // The score of a user phrase that does not compete with a dictionary entry.
  static constexpr double kUserUnigramScore = 0;

  McBopomofoLM();

  McBopomofoLM(const McBopomofoLM&) = delete;
  McBopomofoLM(McBopomofoLM&&) = delete;
  McBopomofoLM& operator=(const McBopomofoLM&) = delete;
  McBopomofoLM& operator=(McBopomofoLM&&) = delete;

  // Loads (or reloads) a data file. A nullptr keeps the current data.
  void loadLanguageModel(const char* languageModelDataPath);
  void loadAssociatedPhrasesV2(const char* associatedPhrasesPath);

  bool isDataModelLoaded() const;

  // Loads (or reloads) the user files. A nullptr unloads that file.
  void loadUserPhrases(const char* userPhrasesDataPath,
                       const char* excludedPhrasesDataPath);
  void loadPhraseReplacementMap(const char* phraseReplacementPath);

  // Returns a list of unigrams for the reading. For example, if the reading is
  // "ㄇㄚ", the return may be [unigram("嗎"), unigram("媽") and so on.
  std::vector<Formosa::Gramambular2::LanguageModel::Unigram> getUnigrams(
      const std::string& key) override;

  bool hasUnigrams(const std::string& key) override;

  std::vector<AssociatedPhrasesV2::Phrase> findAssociatedPhrasesV2(
      const std::string& prefixValue,
      const std::vector<std::string>& prefixReadings) const;

  void setPhraseReplacementEnabled(bool enabled);
  bool phraseReplacementEnabled() const;

  void setExternalConverterEnabled(bool enabled);
  void setExternalConverter(
      std::function<std::string(const std::string&)> externalConverter);

  // Returns the expansion of a macro, or the input if it is not one.
  std::string convertMacro(const std::string& input) const;

  // Methods to allow loading in-memory data for testing purposes. The data is
  // copied.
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
