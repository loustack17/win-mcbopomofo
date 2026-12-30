#pragma once

#include <windows.h>

#include <string_view>
#include <vector>

namespace typing_test {

struct Keystroke {
  WORD key = 0;
  bool shift = false;
  bool control = false;
};

// Reads US keyboard text in which {Enter}, {S-Left}, {C-,}, {Shift} and the
// like name the keys that have no character of their own.
std::vector<Keystroke> Keystrokes(std::string_view script);

// Presses one key after another, each after this thread has received the one
// before it. Only for windows of this thread.
void TypeInOwnWindow(std::string_view script);

// Presses one key after another at the pace of a fast typist.
void TypeSteadily(std::string_view script);

// Puts all the presses into the input queue at once.
void TypeAtOnce(std::string_view script);

}  // namespace typing_test
