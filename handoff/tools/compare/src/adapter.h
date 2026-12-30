// Everything that differs between the two trees. The driver knows only this and
// InputController's public API.
#pragma once
#include <filesystem>
#include <memory>
#include <string>

#include "InputController.h"
#include "Ipc.h"
#include "LanguageModelLoader.h"
#include "McBopomofoLM.h"
#include "VariantAnnotator.h"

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

struct Env {
  std::shared_ptr<McBopomofo::McBopomofoLM> lm;
  std::shared_ptr<McBopomofo::VariantAnnotator> annotator;
  std::shared_ptr<McBopomofo::UserPhraseAdder> phrases;
  McBopomofo::UIInterface* ui = nullptr;
  std::string dictionaryJson;  // Empty: no dictionary services are loaded.
  std::filesystem::path usagePath;
};

std::unique_ptr<McBopomofo::InputController> makeController(const Env& env);
bool pressKey(McBopomofo::InputController& controller, const McBopomofo::IPC::KeyEventPayload& key);
// The state's name, for coverage counters only; "" when the tree cannot tell.
std::string probeState(McBopomofo::InputController& controller);

}  // namespace harness
