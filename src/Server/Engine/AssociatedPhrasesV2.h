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

#ifndef SRC_ENGINE_ASSOCIATEDPHRASESV2_H_
#define SRC_ENGINE_ASSOCIATEDPHRASESV2_H_

#include <string>
#include <utility>
#include <vector>

namespace McBopomofo {

class AssociatedPhrasesV2 {
 public:
  // The value and readings include the prefix that was searched for.
  struct Phrase {
    Phrase(std::string v, std::vector<std::string> r)
        : value(std::move(v)), readings(std::move(r)) {}

    std::string combinedReading() const;

    const std::string value;
    const std::vector<std::string> readings;
  };

  static std::vector<std::string> SplitReadings(
      const std::string& combinedReading);

  static std::string CombineReadings(const std::vector<std::string>& readings);
};

}  // namespace McBopomofo

#endif  // SRC_ENGINE_ASSOCIATEDPHRASESV2_H_
