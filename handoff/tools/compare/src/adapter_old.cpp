#include <cstdio>

#include "KeyHandler.h"
#include "WindowsKeyBridge.h"
#include "adapter.h"

using namespace McBopomofo;
namespace IS = McBopomofo::InputStates;

namespace harness {
namespace {

std::string fill(const char* form, const std::string& a, const std::string& b = "", const std::string& c = "") {
  const std::string* args[] = {&a, &b, &c};
  std::string out;
  int next = 0;
  for (const char* p = form; *p; ++p) {
    if (*p == '%' && (p[1] == 's' || p[1] == 'd')) { out += *args[next++]; ++p; } else out += *p;
  }
  return out;
}

struct HandlerStrings : McBopomofo::LocalizedStrings {
  std::string cursorIsBetweenSyllables(const std::string& a, const std::string& b) override { return fill(text::kCursorBetween, a, b); }
  std::string syllablesRequired(size_t n) override { return fill(text::kSyllablesRequired, std::to_string(n)); }
  std::string syllablesMaximum(size_t n) override { return fill(text::kSyllablesMaximum, std::to_string(n)); }
  std::string phraseAlreadyExists() override { return text::kExists; }
  std::string pressEnterToAddThePhrase() override { return text::kPressEnter; }
  // Production only ever returned the status.
  std::string markedWithSyllablesAndStatus(const std::string&, const std::string&, const std::string& status) override { return status; }
  std::string bopomofoFontAnnotationModeTooltip(bool, bool pua) override { return pua ? text::kAnnotationPua : text::kAnnotation; }
  std::string markingNotAvailableInFontAnnotationMode() override { return text::kNoMarkInAnnotation; }
};

struct ControllerStrings : InputController::LocalizedStrings {
  std::string boost() override { return text::kBoost; }
  std::string exclude() override { return text::kExclude; }
  std::string cancel() override { return text::kCancel; }
  std::string boostPrompt() override { return text::kBoostPrompt; }
  std::string excludePrompt() override { return text::kExcludePrompt; }
};

}  // namespace

std::unique_ptr<InputController> makeController(const Env& env) {
  auto handler = std::make_shared<KeyHandler>(env.lm, env.annotator, env.phrases, std::make_unique<HandlerStrings>());
  handler->setCandidateUsagePath(env.usagePath);
  if (!env.dictionaryJson.empty()) handler->getDictionaryServices()->load(env.dictionaryJson);
  return std::make_unique<InputController>(handler, env.ui, std::make_unique<ControllerStrings>());
}

bool pressKey(InputController& controller, const IPC::KeyEventPayload& key) {
  return controller.handleKey(mapIpcKey(key));
}

std::string probeState(InputController& controller) {
  InputState* s = controller.currentState();
  if (dynamic_cast<IS::Empty*>(s)) return "Empty";
  if (dynamic_cast<IS::Inputting*>(s)) return "Inputting";
  if (dynamic_cast<IS::ChoosingPunctuationList*>(s)) return "PunctuationList";
  if (dynamic_cast<IS::ChoosingCandidate*>(s)) return "Choosing";
  if (dynamic_cast<IS::Marking*>(s)) return "Marking";
  if (dynamic_cast<IS::SelectingDictionary*>(s)) return "Dictionary";
  if (auto* a = dynamic_cast<IS::AssociatedPhrases*>(s)) {
    if (a->autoTriggered) return "AssocAuto";
    return dynamic_cast<IS::ChoosingCandidate*>(a->previousState.get()) ? "AssocOverChoosing" : "AssocOverInputting";
  }
  if (dynamic_cast<IS::AssociatedPhrasesPlain*>(s)) return "AssocPlain";
  if (dynamic_cast<IS::NumberInput*>(s)) return "Number";
  if (dynamic_cast<IS::Big5*>(s)) return "Big5";
  if (dynamic_cast<IS::IcuTransformInput*>(s)) return "Transliteration";
  if (dynamic_cast<IS::SelectingFeature*>(s)) return "Feature";
  if (dynamic_cast<IS::SelectingDateMacro*>(s)) return "DateMenu";
  if (auto* m = dynamic_cast<IS::CustomMenu*>(s)) return m->tooltip == text::kBoostPrompt ? "BoostMenu" : "ExcludeMenu";
  return "?";
}

}  // namespace harness
