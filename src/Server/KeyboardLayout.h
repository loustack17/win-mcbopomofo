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
#ifndef SRC_KEYBOARDLAYOUT_H_
#define SRC_KEYBOARDLAYOUT_H_

#include <array>
#include <string_view>
#include <utility>

namespace McBopomofo {

enum class KeyboardLayout { Standard, ETen, Hsu, ETen26, IBM, HanyuPinyin };

// The names used in the settings file and in punctuation unigram keys.
inline constexpr std::array<std::pair<KeyboardLayout, const char*>, 6>
    kKeyboardLayoutNames{{{KeyboardLayout::Standard, "Standard"},
                          {KeyboardLayout::ETen, "ETen"},
                          {KeyboardLayout::Hsu, "Hsu"},
                          {KeyboardLayout::ETen26, "ETen26"},
                          {KeyboardLayout::IBM, "IBM"},
                          {KeyboardLayout::HanyuPinyin, "HanyuPinyin"}}};

inline const char* KeyboardLayoutName(KeyboardLayout layout) {
  for (const auto& [candidate, name] : kKeyboardLayoutNames) {
    if (candidate == layout) {
      return name;
    }
  }
  return "Standard";
}

// An unknown name selects the Standard layout.
inline KeyboardLayout KeyboardLayoutFromName(std::string_view name) {
  for (const auto& [layout, candidate] : kKeyboardLayoutNames) {
    if (candidate == name) {
      return layout;
    }
  }
  return KeyboardLayout::Standard;
}

}  // namespace McBopomofo

#endif  // SRC_KEYBOARDLAYOUT_H_
