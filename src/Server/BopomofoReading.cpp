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
#include "BopomofoReading.h"

#include "RustCore.h"

namespace McBopomofo {

namespace {

constexpr McbKeyboardLayout ToRust(KeyboardLayout layout) {
  return static_cast<McbKeyboardLayout>(layout);
}

static_assert(ToRust(KeyboardLayout::Standard) == kMcbLayoutStandard);
static_assert(ToRust(KeyboardLayout::ETen) == kMcbLayoutETen);
static_assert(ToRust(KeyboardLayout::Hsu) == kMcbLayoutHsu);
static_assert(ToRust(KeyboardLayout::ETen26) == kMcbLayoutETen26);
static_assert(ToRust(KeyboardLayout::IBM) == kMcbLayoutIBM);
static_assert(ToRust(KeyboardLayout::HanyuPinyin) == kMcbLayoutHanyuPinyin);

}  // namespace

void BopomofoReading::Deleter::operator()(void* reading) const {
  mcb_reading_free(reading);
}

BopomofoReading::BopomofoReading() : reading_(mcb_reading_new()) {}

void BopomofoReading::setKeyboardLayout(KeyboardLayout layout) {
  layout_ = layout;
  mcb_reading_set_layout(reading_.get(), ToRust(layout));
}

bool BopomofoReading::isValidKey(char key) const {
  return mcb_reading_accepts(reading_.get(), key);
}

bool BopomofoReading::combineKey(char key) {
  return mcb_reading_push(reading_.get(), key);
}

void BopomofoReading::backspace() { mcb_reading_backspace(reading_.get()); }

void BopomofoReading::clear() { mcb_reading_clear(reading_.get()); }

bool BopomofoReading::isEmpty() const {
  return mcb_reading_state(reading_.get()).isEmpty;
}

bool BopomofoReading::hasToneMarker() const {
  return mcb_reading_state(reading_.get()).hasTone;
}

bool BopomofoReading::hasToneMarkerOnly() const {
  return mcb_reading_state(reading_.get()).hasToneOnly;
}

std::string BopomofoReading::composedString() const {
  std::string text;
  mcb_reading_display_text(reading_.get(), AppendTo(text));
  return text;
}

std::string BopomofoReading::syllable() const {
  std::string text;
  mcb_reading_syllable(reading_.get(), AppendTo(text));
  return text;
}

}  // namespace McBopomofo
