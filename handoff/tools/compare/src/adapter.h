// Everything that differs between the two trees. The driver knows only this and
// InputController's public API.
#pragma once
#include <chrono>
#include <filesystem>
#include <memory>
#include <string>

#include "InputController.h"
#include "Ipc.h"

// The configuration the driver chooses. Layouts, candidate keys and selection
// actions are numbered in the order the settings offer them; a number past the
// last one stands for a text that the settings file does not know.
struct Cfg {
  int mode = 0, layout = 0, after = 0, moveCursor = 0, lower = 0, escClears = 0, shiftEnter = 1, ctrlEnter = 0,
      associated = 0, halfWidth = 0, convert = 0, annotation = 0, repeated = 0, usage = 0, spaceChooses = 1,
      keys = 0, keyCount = 9, vertical = 0, action = 0, font = 16, beep = 1, color = 0, replacement = 0;
};
// The settings up to sBeep are the input session's and differ between the trees.
enum Setting {
  sMode, sLayout, sAfter, sMoveCursor, sLower, sEscClears, sShiftEnter, sCtrlEnter, sAssociated, sHalfWidth, sConvert,
  sAnnotation, sRepeated, sUsage, sSpaceChooses, sKeys, sKeyCount, sVertical, sAction, sFont, sBeep, sColor, sReplacement, sCount
};

namespace harness {

// The localized texts. The old tree gets them through virtual methods, a tree
// that takes templates gets the same strings with %s and %d.
namespace text {
inline const char* const kCursorBetween = "between {%s|%s}";       // previous, next reading
inline const char* const kSyllablesRequired = "need {%d}";
inline const char* const kSyllablesMaximum = "max {%d}";
inline const char* const kExists = "exists";
inline const char* const kPressEnter = "enter";
inline const char* const kAnnotation = "annot";
inline const char* const kAnnotationPua = "annot-pua";
inline const char* const kNoMarkInAnnotation = "no-mark";
inline const char* const kBoost = "boost";
inline const char* const kExclude = "exclude";
inline const char* const kCancel = "cancel";
inline const char* const kBoostPrompt = "boost?";
inline const char* const kExcludePrompt = "exclude?";
}  // namespace text

// The dictionaries of a data directory with the user's files, as the tree loads
// and edits them. Each side loads them in its own way.
struct Language;
// userDirectory is created, and must be named as the old tree names it.
std::shared_ptr<Language> openLanguage(const std::string& dataDirectory, const std::filesystem::path& userDirectory);
// What the server does on its own when it sees that a user file has changed.
void reloadUserFiles(Language& language);
inline const char* const kUserDirectoryName = "WinMcBopomofo";

// A modification time that no other write has had, however fast they follow.
inline void stampFile(const std::filesystem::path& path) {
  static int stamps = 0;
  std::filesystem::last_write_time(path, std::filesystem::file_time_type{std::chrono::seconds(++stamps)});
}

struct Env {
  std::shared_ptr<Language> language;
  McBopomofo::UIInterface* ui = nullptr;
  std::string dictionaryJson;  // Empty: no dictionary services are loaded.
  std::filesystem::path usagePath;
};

std::unique_ptr<McBopomofo::InputController> makeController(const Env& env);
bool pressKey(McBopomofo::InputController& controller, const McBopomofo::IPC::KeyEventPayload& key);
// Takes over one of the input session's settings.
void applySetting(McBopomofo::InputController& controller, const Cfg& cfg, Setting setting);
// Takes over all of them, as after a start or when the settings file changes.
void applyConfig(McBopomofo::InputController& controller, const Cfg& cfg);
// As from the tray menu, which only the old tree has.
void toggleConversion(McBopomofo::InputController& controller, bool wasEnabled);
// The state's name, for coverage counters only; "" when the tree cannot tell.
std::string probeState(McBopomofo::InputController& controller);

}  // namespace harness
