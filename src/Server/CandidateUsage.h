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
#include <memory>
#include <string>

namespace McBopomofo {

// C++ interface to the Rust implementation in rust/src/candidate_usage.rs.
class CandidateUsage {
 public:
  CandidateUsage();

  // Sets the file and loads the existing counts from it.
  void setPath(const std::filesystem::path& path);

  // Deleting the file while running clears the counts at the next record().
  void record(const std::string& reading, const std::string& value);

  // Returns 0 for candidates selected too rarely to affect the order.
  [[nodiscard]] size_t weight(const std::string& reading,
                              const std::string& value) const;

 private:
  struct Deleter {
    void operator()(void* usage) const;
  };
  std::unique_ptr<void, Deleter> usage_;
};

}  // namespace McBopomofo

#endif  // SRC_CANDIDATEUSAGE_H_
