#include "RustCore.h"
#include "WindowsKeyBridge.h"
#include "adapter.h"

using namespace McBopomofo;

namespace harness {

struct Language {
  LanguageDataHandle data;
};

std::shared_ptr<Language> openLanguage(const std::string& dataDirectory, const std::filesystem::path& userDirectory) {
  auto data = OpenLanguageData(dataDirectory, userDirectory.string());
  if (!mcb_language_data_is_model_loaded(data.get())) return nullptr;
  return std::make_shared<Language>(Language{std::move(data)});
}

void reloadUserFiles(Language& language) { mcb_language_data_reload_user_files(language.data.get()); }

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
  auto controller = std::make_unique<InputController>(env.language->data, env.ui, strings);
  controller->setCandidateUsagePath(env.usagePath);
  if (!env.dictionaryJson.empty()) controller->loadDictionaryServices(env.dictionaryJson);
  return controller;
}

bool pressKey(InputController& controller, const IPC::KeyEventPayload& key) {
  return controller.handleKey(mapIpcKey(key));
}

void toggleConversion(InputController& controller, bool wasEnabled) { controller.setChineseConversionEnabled(!wasEnabled); }

std::string probeState(InputController&) { return ""; }

}  // namespace harness
