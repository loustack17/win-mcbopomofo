// Copyright (c) 2024 and onwards The McBopomofo Authors.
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

#include "AssociatedPhrasesV2.h"

#include <sstream>
#include <string>
#include <vector>

namespace McBopomofo {

static constexpr char kSeparatorChar = '-';
static constexpr char kSpecialSymbolAffix = '_';

std::string AssociatedPhrasesV2::Phrase::combinedReading() const {
  return CombineReadings(readings);
}

std::vector<std::string> AssociatedPhrasesV2::SplitReadings(
    const std::string& combinedReading) {
  std::vector<std::string> readings;
  if (combinedReading.empty()) {
    return readings;
  }

  auto begin = combinedReading.cbegin();
  auto it = combinedReading.cbegin();
  auto end = combinedReading.cend();

  auto prev = it;

  while (it != end) {
    if (*it == kSeparatorChar) {
      // Edge case: handle the case where the reading is _punctuation_-.
      if (it != begin && *(it - 1) == kSpecialSymbolAffix) {
        // But we need to handle the _punctuation__ case, too.
        if (!(it - 1 != begin && *(it - 2) == kSpecialSymbolAffix)) {
          ++it;
          continue;
        }
      }

      readings.emplace_back(std::string(prev, it));
      prev = ++it;
      continue;
    }
    ++it;
  }
  readings.emplace_back(std::string(prev, it));

  return readings;
}

std::string AssociatedPhrasesV2::CombineReadings(
    const std::vector<std::string>& readings) {
  std::stringstream sst;
  for (size_t i = 0, s = readings.size(); i < s; ++i) {
    sst << readings[i];
    if (i + 1 < s) {
      sst << kSeparatorChar;
    }
  }
  return sst.str();
}

}  // namespace McBopomofo
