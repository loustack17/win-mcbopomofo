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

#ifndef SRC_CANDIDATEUSAGE_H_
#define SRC_CANDIDATEUSAGE_H_

#include <cstddef>
#include <filesystem>
#include <map>
#include <string>
#include <utility>

namespace McBopomofo {

// Counts how often the user explicitly picks each candidate, so that candidate
// lists can favor frequently used ones. Counts are kept in memory and, when a
// path is set, saved to a UTF-8 file with one "count<TAB>reading<TAB>value"
// record per line.
class CandidateUsage {
 public:
  // Fewer selections than this do not affect the order, so that an occasional
  // choice does not move candidates around.
  static constexpr size_t kMinimumCount = 2;

  // Sets the file and loads the existing counts from it.
  void setPath(const std::filesystem::path& path);

  // Deleting the file while running clears the counts at the next record().
  void record(const std::string& reading, const std::string& value);

  // Returns 0 if the candidate has not been selected at least kMinimumCount
  // times.
  [[nodiscard]] size_t weight(const std::string& reading,
                              const std::string& value) const;

 private:
  void load();
  bool save() const;

  std::filesystem::path path_;
  bool fileExpected_ = false;
  std::map<std::pair<std::string, std::string>, size_t> counts_;
};

}  // namespace McBopomofo

#endif  // SRC_CANDIDATEUSAGE_H_
