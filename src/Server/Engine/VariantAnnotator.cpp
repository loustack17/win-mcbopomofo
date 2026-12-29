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

#include "VariantAnnotator.h"

#include <cassert>

#include "RustCore.h"

namespace McBopomofo {

// std::filesystem::path::string() is in the ANSI code page on Windows, while
// Rust expects UTF-8.
static bool LoadFile(void* annotator, McbAnnotationDatabase database,
                     const std::filesystem::path& path) {
  const auto utf8 = path.u8string();
  return mcb_annotator_load_file(
      annotator, database,
      {reinterpret_cast<const char*>(utf8.data()), utf8.size()});
}

void VariantAnnotator::Deleter::operator()(void* annotator) const {
  mcb_annotator_free(annotator);
}

VariantAnnotator::VariantAnnotator() : annotator_(mcb_annotator_new()) {}

bool VariantAnnotator::loadPUAFile(const std::filesystem::path& bpmfvsPUAPath) {
  return LoadFile(annotator_.get(), kMcbPuaDatabase, bpmfvsPUAPath);
}

bool VariantAnnotator::loadVariantsFile(
    const std::filesystem::path& bpmfvsVariantsPath) {
  return LoadFile(annotator_.get(), kMcbVariantsDatabase, bpmfvsVariantsPath);
}

void VariantAnnotator::loadPUAMap(const char* data, size_t length) {
  mcb_annotator_load_data(annotator_.get(), kMcbPuaDatabase, {data, length});
}

void VariantAnnotator::loadVariantsMap(const char* data, size_t length) {
  mcb_annotator_load_data(annotator_.get(), kMcbVariantsDatabase,
                          {data, length});
}

bool VariantAnnotator::loaded() const {
  return mcb_annotator_is_loaded(annotator_.get());
}

VariantAnnotator::Result VariantAnnotator::annotateSingleCharacter(
    const std::string& value, const std::string& reading) const {
  Result result;
  const McbAnnotationFlags flags =
      mcb_annotator_annotate(annotator_.get(), ToSlice(value), ToSlice(reading),
                             AppendTo(result.annotatedString));
  result.hasVariantSelectors = flags.hasVariantSelector;
  result.hasPUACodePoints = flags.hasPua;
  return result;
}

VariantAnnotator::CombinedResult VariantAnnotator::annotate(
    const std::vector<std::string>& values,
    const std::vector<std::string>& readings) const {
  assert(values.size() == readings.size());

  CombinedResult combinedResult;
  if (values.size() != readings.size()) {
    return combinedResult;
  }

  combinedResult.accumulatedStringLength.push_back(0);

  for (size_t i = 0, s = values.size(); i < s; i++) {
    Result result = annotateSingleCharacter(values[i], readings[i]);
    combinedResult.annotatedString += result.annotatedString;
    combinedResult.hasPUACodePoints |= result.hasPUACodePoints;
    combinedResult.hasVariantSelectors |= result.hasVariantSelectors;
    combinedResult.accumulatedStringLength.push_back(
        combinedResult.annotatedString.length());
  }
  return combinedResult;
}

}  // namespace McBopomofo
