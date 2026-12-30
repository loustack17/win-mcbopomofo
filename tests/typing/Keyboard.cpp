#include "Keyboard.h"

#include <string>

#include "Desktop.h"

namespace typing_test {

namespace {

constexpr std::chrono::milliseconds kKeyInterval(60);

struct Named {
  std::string_view name;
  WORD key;
};

constexpr Named kNamedKeys[] = {
    {"Enter", VK_RETURN}, {"Esc", VK_ESCAPE},    {"Bs", VK_BACK},
    {"Del", VK_DELETE},   {"Tab", VK_TAB},       {"Left", VK_LEFT},
    {"Right", VK_RIGHT},  {"Down", VK_DOWN},     {"Home", VK_HOME},
    {"End", VK_END},      {"PageDown", VK_NEXT}, {"Shift", VK_SHIFT},
    {"Num4", VK_NUMPAD4}, {"Num5", VK_NUMPAD5},
};

Keystroke CharacterKey(char character) {
  static const HKL us = LoadKeyboardLayoutW(L"00000409", KLF_NOTELLSHELL);
  const SHORT scan = VkKeyScanExA(character, us);
  return {LOBYTE(scan), (HIBYTE(scan) & 1) != 0, false};
}

Keystroke NamedKey(std::string_view name) {
  const bool shift = name.starts_with("S-");
  const bool control = name.starts_with("C-");
  if (shift || control) name.remove_prefix(2);
  Keystroke stroke;
  if (name.size() == 1) stroke = CharacterKey(name.front());
  for (const auto& [known, key] : kNamedKeys) {
    if (name == known) stroke.key = key;
  }
  if (!stroke.key) throw Failure("unknown key " + std::string(name));
  stroke.shift = stroke.shift || shift;
  stroke.control = control;
  return stroke;
}

bool IsExtended(WORD key) {
  return key == VK_LEFT || key == VK_RIGHT || key == VK_UP || key == VK_DOWN ||
         key == VK_HOME || key == VK_END || key == VK_DELETE ||
         key == VK_PRIOR || key == VK_NEXT;
}

INPUT KeyInput(WORD key, bool released) {
  INPUT input = {};
  input.type = INPUT_KEYBOARD;
  input.ki.wVk = key;
  input.ki.wScan = static_cast<WORD>(MapVirtualKeyW(key, MAPVK_VK_TO_VSC));
  input.ki.dwFlags = (released ? KEYEVENTF_KEYUP : 0) |
                     (IsExtended(key) ? KEYEVENTF_EXTENDEDKEY : 0);
  return input;
}

std::vector<WORD> Modifiers(const Keystroke& stroke) {
  std::vector<WORD> modifiers;
  if (stroke.shift) modifiers.push_back(VK_SHIFT);
  if (stroke.control) modifiers.push_back(VK_CONTROL);
  return modifiers;
}

void Send(std::vector<INPUT> inputs) {
  const UINT count = static_cast<UINT>(inputs.size());
  if (SendInput(count, inputs.data(), sizeof(INPUT)) != count) {
    throw Failure("SendInput failed: " + std::to_string(GetLastError()));
  }
}

bool IsDown(WORD key) { return (GetKeyState(key) & 0x8000) != 0; }

void Hold(WORD key, bool down) {
  Send({KeyInput(key, !down)});
  Require([=] { return IsDown(key) == down; }, "a modifier did not arrive");
}

// Leaves no modifier down, which would garble every later key, when typing
// fails.
class HeldModifiers {
 public:
  HeldModifiers() = default;
  ~HeldModifiers() {
    for (const WORD key : keys_) {
      INPUT release = KeyInput(key, true);
      SendInput(1, &release, sizeof(INPUT));
    }
  }
  HeldModifiers(const HeldModifiers&) = delete;
  HeldModifiers& operator=(const HeldModifiers&) = delete;

  void Press(WORD key) {
    keys_.push_back(key);
    Hold(key, true);
  }
  void Release() {
    for (const WORD key : keys_) Hold(key, false);
    keys_.clear();
  }

 private:
  std::vector<WORD> keys_;
};

// The toggle bit of a key flips each time the thread receives a press of it.
void Tap(WORD key) {
  const SHORT before = GetKeyState(key) & 1;
  Send({KeyInput(key, false), KeyInput(key, true)});
  Require([=] { return (GetKeyState(key) & 1) != before && !IsDown(key); },
          "a key press did not arrive");
}

std::vector<INPUT> Presses(const Keystroke& stroke) {
  const std::vector<WORD> modifiers = Modifiers(stroke);
  std::vector<INPUT> inputs;
  for (const WORD key : modifiers) inputs.push_back(KeyInput(key, false));
  inputs.push_back(KeyInput(stroke.key, false));
  inputs.push_back(KeyInput(stroke.key, true));
  for (const WORD key : modifiers) inputs.push_back(KeyInput(key, true));
  return inputs;
}

}  // namespace

std::vector<Keystroke> Keystrokes(std::string_view script) {
  std::vector<Keystroke> strokes;
  for (size_t i = 0; i < script.size(); ++i) {
    if (script[i] != '{') {
      strokes.push_back(CharacterKey(script[i]));
      continue;
    }
    const size_t end = script.find('}', i);
    strokes.push_back(NamedKey(script.substr(i + 1, end - i - 1)));
    i = end;
  }
  return strokes;
}

void TypeInOwnWindow(std::string_view script) {
  for (const Keystroke& stroke : Keystrokes(script)) {
    HeldModifiers held;
    for (const WORD modifier : Modifiers(stroke)) held.Press(modifier);
    Tap(stroke.key);
    held.Release();
  }
}

void TypeSteadily(std::string_view script) {
  for (const Keystroke& stroke : Keystrokes(script)) {
    Send(Presses(stroke));
    WaitUntil([] { return false; }, kKeyInterval);
  }
}

void TypeAtOnce(std::string_view script) {
  std::vector<INPUT> inputs;
  for (const Keystroke& stroke : Keystrokes(script)) {
    const std::vector<INPUT> presses = Presses(stroke);
    inputs.insert(inputs.end(), presses.begin(), presses.end());
  }
  Send(std::move(inputs));
}

}  // namespace typing_test
