#include "WindowsKeyBridge.h"
#include "adapter.h"

using namespace McBopomofo;

namespace harness {

std::unique_ptr<InputController> makeController(const Env& env) {
  InputController::LocalizedStrings strings;
  strings.cursorBetweenSyllables = text::kCursorBetween;
  strings.syllablesRequired = text::kSyllablesRequired;
  strings.syllablesMaximum = text::kSyllablesMaximum;
  strings.phraseAlreadyExists = text::kExists;
  strings.pressEnterToAddThePhrase = text::kPressEnter;
  strings.markingNotAvailable = text::kNoMarkInAnnotation;
  strings.fontAnnotationTooltip = text::kAnnotation;
  strings.fontAnnotationTooltipAdvanced = text::kAnnotationPua;
  strings.boost = text::kBoost;
  strings.exclude = text::kExclude;
  strings.cancel = text::kCancel;
  strings.boostPrompt = text::kBoostPrompt;
  strings.excludePrompt = text::kExcludePrompt;
  auto controller = std::make_unique<InputController>(env.lm, env.annotator, env.phrases, env.ui, strings);
  controller->setCandidateUsagePath(env.usagePath);
  if (!env.dictionaryJson.empty()) controller->loadDictionaryServices(env.dictionaryJson);
  return controller;
}

bool pressKey(InputController& controller, const IPC::KeyEventPayload& key) {
  return controller.handleKey(mapIpcKey(key));
}

std::string probeState(InputController&) { return ""; }

}  // namespace harness
