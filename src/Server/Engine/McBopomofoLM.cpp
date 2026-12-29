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

#include "McBopomofoLM.h"

#include <string>
#include <utility>
#include <vector>

#include "RustCore.h"

namespace McBopomofo {

using Converter = std::function<std::string(const std::string&)>;
using Unigrams = std::vector<Formosa::Gramambular2::LanguageModel::Unigram>;

static std::string ToString(McbUtf8Slice text) {
  return {text.data, text.length};
}

static void Convert(void* context, McbUtf8Slice text, McbTextReceiver output) {
  const std::string input = ToString(text);
  const auto& converter = *static_cast<const Converter*>(context);
  std::string result = input;
  if (converter) {
    // An exception must not reach Rust; the text then stays unconverted.
    try {
      result = converter(input);
    } catch (...) {
    }
  }
  output.receive(output.context, ToSlice(result));
}

static void LoadFile(void* dictionary, McbDictionaryData data,
                     const char* path) {
  const std::string text = path ? path : "";
  mcb_dictionary_load_file(dictionary, data, ToSlice(text));
}

void McBopomofoLM::Deleter::operator()(void* dictionary) const {
  mcb_dictionary_free(dictionary);
}

McBopomofoLM::McBopomofoLM() : dictionary_(mcb_dictionary_new()) {
  mcb_dictionary_set_converter(dictionary_.get(),
                               {&Convert, &externalConverter_});
}

void McBopomofoLM::loadLanguageModel(const char* languageModelDataPath) {
  if (languageModelDataPath) {
    LoadFile(dictionary_.get(), kMcbModel, languageModelDataPath);
  }
}

void McBopomofoLM::loadAssociatedPhrasesV2(const char* associatedPhrasesPath) {
  if (associatedPhrasesPath) {
    LoadFile(dictionary_.get(), kMcbAssociatedPhrases, associatedPhrasesPath);
  }
}

bool McBopomofoLM::isDataModelLoaded() const {
  return mcb_dictionary_is_model_loaded(dictionary_.get());
}

void McBopomofoLM::loadUserPhrases(const char* userPhrasesDataPath,
                                   const char* excludedPhrasesDataPath) {
  LoadFile(dictionary_.get(), kMcbUserPhrases, userPhrasesDataPath);
  LoadFile(dictionary_.get(), kMcbExcludedPhrases, excludedPhrasesDataPath);
}

void McBopomofoLM::loadPhraseReplacementMap(const char* phraseReplacementPath) {
  LoadFile(dictionary_.get(), kMcbReplacements, phraseReplacementPath);
}

Unigrams McBopomofoLM::getUnigrams(const std::string& key) {
  Unigrams unigrams;
  mcb_dictionary_unigrams(dictionary_.get(), ToSlice(key),
                          {[](void* context, McbUtf8Slice value, double score,
                              McbUtf8Slice rawValue) {
                             static_cast<Unigrams*>(context)->emplace_back(
                                 ToString(value), score, ToString(rawValue));
                           },
                           &unigrams});
  return unigrams;
}

bool McBopomofoLM::hasUnigrams(const std::string& key) {
  return mcb_dictionary_has_unigrams(dictionary_.get(), ToSlice(key));
}

std::vector<AssociatedPhrasesV2::Phrase> McBopomofoLM::findAssociatedPhrasesV2(
    const std::string& prefixValue,
    const std::vector<std::string>& prefixReadings) const {
  std::vector<McbUtf8Slice> readings;
  readings.reserve(prefixReadings.size());
  for (const auto& reading : prefixReadings) {
    readings.push_back(ToSlice(reading));
  }

  std::vector<AssociatedPhrasesV2::Phrase> phrases;
  mcb_dictionary_associated_phrases(
      dictionary_.get(), ToSlice(prefixValue), readings.data(), readings.size(),
      {[](void* context, McbUtf8Slice value, const McbUtf8Slice* slices,
          size_t count) {
         std::vector<std::string> phraseReadings;
         phraseReadings.reserve(count);
         for (size_t i = 0; i < count; ++i) {
           phraseReadings.push_back(ToString(slices[i]));
         }
         static_cast<std::vector<AssociatedPhrasesV2::Phrase>*>(context)
             ->emplace_back(ToString(value), std::move(phraseReadings));
       },
       &phrases});
  return phrases;
}

void McBopomofoLM::setPhraseReplacementEnabled(bool enabled) {
  mcb_dictionary_set_replacement_enabled(dictionary_.get(), enabled);
}

bool McBopomofoLM::phraseReplacementEnabled() const {
  return mcb_dictionary_is_replacement_enabled(dictionary_.get());
}

void McBopomofoLM::setExternalConverterEnabled(bool enabled) {
  mcb_dictionary_set_converter_enabled(dictionary_.get(), enabled);
}

void McBopomofoLM::setExternalConverter(Converter externalConverter) {
  externalConverter_ = std::move(externalConverter);
}

std::string McBopomofoLM::convertMacro(const std::string& input) const {
  std::string expansion;
  return mcb_expand_macro(ToSlice(input), AppendTo(expansion)) ? expansion
                                                               : input;
}

void McBopomofoLM::loadLanguageModel(const char* data, size_t length) {
  mcb_dictionary_load_data(dictionary_.get(), kMcbModel, {data, length});
}

void McBopomofoLM::loadAssociatedPhrasesV2(const char* data, size_t length) {
  mcb_dictionary_load_data(dictionary_.get(), kMcbAssociatedPhrases,
                           {data, length});
}

void McBopomofoLM::loadUserPhrases(const char* data, size_t length) {
  mcb_dictionary_load_data(dictionary_.get(), kMcbUserPhrases, {data, length});
}

void McBopomofoLM::loadExcludedPhrases(const char* data, size_t length) {
  mcb_dictionary_load_data(dictionary_.get(), kMcbExcludedPhrases,
                           {data, length});
}

void McBopomofoLM::loadPhraseReplacementMap(const char* data, size_t length) {
  mcb_dictionary_load_data(dictionary_.get(), kMcbReplacements, {data, length});
}

}  // namespace McBopomofo
