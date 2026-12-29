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
#ifndef SRC_BOPOMOFOREADING_H_
#define SRC_BOPOMOFOREADING_H_

#include <memory>
#include <string>

#include "KeyboardLayout.h"

namespace McBopomofo {

// The unfinished reading being typed.
class BopomofoReading {
 public:
  BopomofoReading();

  void setKeyboardLayout(KeyboardLayout layout);
  [[nodiscard]] KeyboardLayout keyboardLayout() const { return layout_; }

  [[nodiscard]] bool isValidKey(char key) const;
  bool combineKey(char key);
  void backspace();
  void clear();

  [[nodiscard]] bool isEmpty() const;
  [[nodiscard]] bool hasToneMarker() const;
  [[nodiscard]] bool hasToneMarkerOnly() const;

  // The text to show, which is the typed letters in Hanyu Pinyin.
  [[nodiscard]] std::string composedString() const;
  // The Bopomofo symbols.
  [[nodiscard]] std::string syllable() const;

 private:
  struct Deleter {
    void operator()(void* reading) const;
  };
  std::unique_ptr<void, Deleter> reading_;
  KeyboardLayout layout_ = KeyboardLayout::Standard;
};

}  // namespace McBopomofo

#endif  // SRC_BOPOMOFOREADING_H_
