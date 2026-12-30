#include "RustCore.h"
#include "WindowsKeyBridge.h"
#include "adapter.h"

using namespace McBopomofo;

namespace harness {
namespace {

// A number past the known ones leaves the default, as such a text in the
// settings file does.
template <class Value>
Value known(int number, Value last, Value fallback) {
  return number <= last ? static_cast<Value>(number) : fallback;
}

void put(McbSettings& settings, const Cfg& cfg, Setting setting) {
  const McbSettings defaults = mcb_settings_default();
  switch (setting) {
    case sMode: settings.typingMode = cfg.mode ? kMcbPlainBopomofo : kMcbMcBopomofo; break;
    case sLayout: settings.layout = known(cfg.layout, kMcbLayoutHanyuPinyin, defaults.layout); break;
    case sAfter: settings.selectsAfterCursor = cfg.after; break;
    case sMoveCursor: settings.movesCursorAfterSelection = cfg.moveCursor; break;
    case sLower: settings.composesUppercaseLetters = cfg.lower; break;
    case sEscClears: settings.escapeClearsAll = cfg.escClears; break;
    case sShiftEnter: settings.shiftEnterOffersPhrases = cfg.shiftEnter; break;
    case sCtrlEnter: settings.ctrlEnter = known(cfg.ctrlEnter, kMcbCtrlEnterBrailleAscii, defaults.ctrlEnter); break;
    case sAssociated: settings.offersAssociatedPhrases = cfg.associated; break;
    case sHalfWidth: settings.halfWidthPunctuation = cfg.halfWidth; break;
    case sConvert: settings.chineseConversion = cfg.convert; break;
    case sAnnotation: settings.fontAnnotation = cfg.annotation; break;
    case sRepeated: settings.repeatedPunctuationCycles = cfg.repeated; break;
    case sUsage: settings.ordersByUsage = cfg.usage; break;
    case sSpaceChooses: settings.spaceChoosesCandidates = cfg.spaceChooses; break;
    case sKeys: settings.selectionKeys = known(cfg.keys, kMcbKeysBottomRow, defaults.selectionKeys); break;
    case sKeyCount:
      settings.pageSize = cfg.keyCount >= 4 && cfg.keyCount <= 9 ? cfg.keyCount : defaults.pageSize;
      break;
    case sVertical: settings.verticalWindow = cfg.vertical; break;
    case sAction: settings.selectionAction = known(cfg.action, kMcbSelectionActionHl, defaults.selectionAction); break;
    case sFont: settings.candidateFontSize = cfg.font; break;
    case sBeep: settings.beepOnError = cfg.beep; break;
    default: break;
  }
}

}  // namespace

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

void applySetting(InputController& controller, const Cfg& cfg, Setting setting) {
  McbSettings settings = controller.settings();
  put(settings, cfg, setting);
  controller.applySettings(settings);
}

void applyConfig(InputController& controller, const Cfg& cfg) {
  McbSettings settings = controller.settings();
  for (int s = 0; s <= sBeep; ++s) put(settings, cfg, static_cast<Setting>(s));
  controller.applySettings(settings);
}

void toggleConversion(InputController& controller, bool wasEnabled) {
  McbSettings settings = controller.settings();
  settings.chineseConversion = !wasEnabled;
  controller.applySettings(settings);
}

std::string probeState(InputController&) { return ""; }

}  // namespace harness
