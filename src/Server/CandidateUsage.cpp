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

#include "Log.h"

// Keep in sync with rust/src/ffi.rs.
extern "C" {
struct McbUtf8Slice {
  const char* data;
  size_t length;
};
void* mcb_candidate_usage_new(McbUtf8Slice path);
void mcb_candidate_usage_free(void* usage);
bool mcb_candidate_usage_record(void* usage, McbUtf8Slice reading,
                                McbUtf8Slice value);
size_t mcb_candidate_usage_weight(const void* usage, McbUtf8Slice reading,
                                  McbUtf8Slice value);
}

namespace McBopomofo {

static McbUtf8Slice ToSlice(const std::string& text) {
  return {text.data(), text.size()};
}

void CandidateUsage::Deleter::operator()(void* usage) const {
  mcb_candidate_usage_free(usage);
}

CandidateUsage::CandidateUsage() : usage_(mcb_candidate_usage_new({})) {}

void CandidateUsage::setPath(const std::filesystem::path& path) {
  const auto utf8Path = path.u8string();
  usage_.reset(mcb_candidate_usage_new(
      {reinterpret_cast<const char*>(utf8Path.data()), utf8Path.size()}));
}

void CandidateUsage::record(const std::string& reading,
                            const std::string& value) {
  if (!mcb_candidate_usage_record(usage_.get(), ToSlice(reading),
                                  ToSlice(value))) {
    FCITX_MCBOPOMOFO_WARN() << "Failed to save candidate usage";
  }
}

size_t CandidateUsage::weight(const std::string& reading,
                              const std::string& value) const {
  return mcb_candidate_usage_weight(usage_.get(), ToSlice(reading),
                                    ToSlice(value));
}

}  // namespace McBopomofo
