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

#include "NumberInputHelper.h"

#include <algorithm>
#include <string>
#include <utility>
#include <vector>

#include "RustCore.h"

namespace McBopomofo {
namespace NumberInputHelper {

static void ReceiveCandidate(void* context, McbUtf8Slice candidate) {
  static_cast<std::vector<std::string>*>(context)->emplace_back(
      candidate.data, candidate.length);
}

std::vector<std::string> FillCandidatesWithNumber(
    std::string number,
    std::shared_ptr<Formosa::Gramambular2::LanguageModel> languageModel) {
  std::vector<std::string> candidates;
  mcb_number_candidates(ToSlice(number), ReceiveCandidate, &candidates);
  if (candidates.empty()) {
    return candidates;
  }

  // Dictionary entries go before the Suzhou numeral, which is always last.
  std::string suzhou = std::move(candidates.back());
  candidates.pop_back();

  std::string key = "_number_" + number;
  if (languageModel && languageModel->hasUnigrams(key)) {
    auto unigrams = languageModel->getUnigrams(key);
    for (const auto& unigram : unigrams) {
      if (std::find(candidates.begin(), candidates.end(), unigram.value()) ==
          candidates.end()) {
        candidates.push_back(unigram.value());
      }
    }
  }

  candidates.push_back(std::move(suzhou));

  return candidates;
}

}  // namespace NumberInputHelper
}  // namespace McBopomofo
