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

#include "CandidateUsage.h"

#include <fstream>
#include <sstream>
#include <system_error>

#include "Log.h"

namespace McBopomofo {

static bool IsStorable(const std::string& field) {
  return !field.empty() && field.find_first_of("\t\r\n") == std::string::npos;
}

void CandidateUsage::setPath(const std::filesystem::path& path) {
  path_ = path;
  load();
}

void CandidateUsage::record(const std::string& reading,
                            const std::string& value) {
  if (!IsStorable(reading) || !IsStorable(value)) {
    return;
  }

  std::error_code err;
  if (fileExpected_ && !std::filesystem::exists(path_, err) && !err) {
    counts_.clear();
  }

  ++counts_[{reading, value}];

  if (!path_.empty()) {
    fileExpected_ = save();
  }
}

size_t CandidateUsage::weight(const std::string& reading,
                              const std::string& value) const {
  auto it = counts_.find({reading, value});
  if (it == counts_.end() || it->second < kMinimumCount) {
    return 0;
  }
  return it->second;
}

void CandidateUsage::load() {
  counts_.clear();
  fileExpected_ = false;

  std::ifstream file(path_, std::ios::binary);
  if (!file) {
    return;
  }
  fileExpected_ = true;

  std::string line;
  while (std::getline(file, line)) {
    if (!line.empty() && line.back() == '\r') {
      line.pop_back();
    }
    std::istringstream fields(line);
    size_t count = 0;
    std::string reading;
    std::string value;
    if (!(fields >> count) || fields.get() != '\t' ||
        !std::getline(fields, reading, '\t') || !std::getline(fields, value) ||
        count == 0 || !IsStorable(reading) || !IsStorable(value)) {
      continue;
    }
    counts_[{reading, value}] = count;
  }
}

bool CandidateUsage::save() const {
  // Write to a temporary file first, so that an interrupted write does not
  // lose the existing counts.
  std::filesystem::path temporaryPath = path_;
  temporaryPath += ".tmp";
  {
    std::ofstream file(temporaryPath, std::ios::binary | std::ios::trunc);
    for (const auto& [candidate, count] : counts_) {
      file << count << '\t' << candidate.first << '\t' << candidate.second
           << '\n';
    }
    file.close();
    if (!file) {
      FCITX_MCBOPOMOFO_WARN() << "Failed to write candidate usage";
      return false;
    }
  }

  std::error_code err;
  std::filesystem::rename(temporaryPath, path_, err);
  if (err) {
    FCITX_MCBOPOMOFO_WARN() << "Failed to save candidate usage: "
                            << err.message();
    return false;
  }
  return true;
}

}  // namespace McBopomofo
