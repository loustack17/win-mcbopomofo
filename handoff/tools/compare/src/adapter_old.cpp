// The old tree's own loader and phrase editing, built as for Windows for its
// file names. The standard headers come first so that they stay Linux ones.
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <memory>
#include <string>
#define _WIN32
#include "LanguageModelLoader.cpp"
#include "TimestampedPath.cpp"
#undef _WIN32

#include "KeyHandler.h"
#include "KeyboardLayout.h"
#include "WindowsKeyBridge.h"
#include "adapter.h"

using namespace McBopomofo;
namespace IS = McBopomofo::InputStates;

namespace McBopomofo {
LogMessageContext::LogMessageContext(const char* level) : level_(level) {}
LogMessageContext::~LogMessageContext() {}
}  // namespace McBopomofo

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

// The loader writes these into new files, which the driver then overwrites.
struct FileHeaders : LanguageModelLoader::LocalizedStrings {
  std::string userPhraseFileHeader() override { return ""; }
  std::string excludedPhraseFileHeader() override { return ""; }
};

// The old loader notices its own edits by modification time only, which two
// edits within one clock tick share. The new tree reloads after every edit.
struct PhraseEditor : UserPhraseAdder {
  std::shared_ptr<LanguageModelLoader> loader;
  explicit PhraseEditor(std::shared_ptr<LanguageModelLoader> l) : loader(std::move(l)) {}
  void addUserPhrase(const std::string_view& reading, const std::string_view& phrase) override {
    loader->addUserPhrase(reading, phrase);
    reload();
  }
  void removeUserPhrase(const std::string_view& reading, const std::string_view& phrase) override {
    loader->removeUserPhrase(reading, phrase);
    reload();
  }
  void reload() {
    for (auto& path : {loader->userPhrasesPath(), loader->excludedPhrasesPath()}) stampFile(path);
    loader->reloadUserModelsIfNeeded();
  }
};

}  // namespace

struct Language {
  std::shared_ptr<LanguageModelLoader> loader;
  std::shared_ptr<PhraseEditor> phrases;
};

std::shared_ptr<Language> openLanguage(const std::string& dataDirectory, const std::filesystem::path& userDirectory) {
  // Read by the Win32 stand-ins that the loader locates its files with.
  setenv("MCB_EXE_PATH", (std::filesystem::path(dataDirectory).parent_path() / "server.exe").c_str(), 1);
  setenv("MCB_APPDATA", userDirectory.parent_path().c_str(), 1);
  auto loader = std::make_shared<LanguageModelLoader>(std::make_unique<FileHeaders>());
  if (!loader->getLM()->isDataModelLoaded() || loader->userDataPath() != userDirectory.string()) return nullptr;
  auto phrases = std::make_shared<PhraseEditor>(loader);
  return std::make_shared<Language>(Language{std::move(loader), std::move(phrases)});
}

void reloadUserFiles(Language& language) { language.loader->reloadUserModelsIfNeeded(); }

std::unique_ptr<InputController> makeController(const Env& env) {
  auto handler = std::make_shared<KeyHandler>(env.language->loader->getLM(), env.language->loader->getVariantAnnotator(),
                                              env.language->phrases, std::make_unique<HandlerStrings>());
  handler->setCandidateUsagePath(env.usagePath);
  if (!env.dictionaryJson.empty()) handler->getDictionaryServices()->load(env.dictionaryJson);
  return std::make_unique<InputController>(handler, env.ui, std::make_unique<ControllerStrings>());
}

bool pressKey(InputController& controller, const IPC::KeyEventPayload& key) {
  return controller.handleKey(mapIpcKey(key));
}

void applySetting(InputController& c, const Cfg& cfg, Setting setting) {
  static const KeyboardLayout layouts[] = {KeyboardLayout::Standard, KeyboardLayout::ETen, KeyboardLayout::Hsu,
                                           KeyboardLayout::ETen26, KeyboardLayout::IBM, KeyboardLayout::HanyuPinyin};
  static const char* const keys[] = {"123456789", "asdfghjkl", "asdfzxcvb", "bogus"};
  static const char* const actions[] = {"None", "JK", "HL", "bogus"};
  switch (setting) {
    case sMode: c.setInputMode(cfg.mode ? InputMode::PlainBopomofo : InputMode::McBopomofo); break;
    case sLayout: c.setKeyboardLayout(layouts[cfg.layout]); break;
    case sAfter: c.setSelectPhraseAfterCursorAsCandidate(cfg.after); break;
    case sMoveCursor: c.setMoveCursorAfterSelection(cfg.moveCursor); break;
    case sLower: c.setPutLowercaseLettersToComposingBuffer(cfg.lower); break;
    case sEscClears: c.setEscKeyClearsEntireComposingBuffer(cfg.escClears); break;
    case sShiftEnter: c.setShiftEnterEnabled(cfg.shiftEnter); break;
    case sCtrlEnter: c.setCtrlEnterKeyBehavior(static_cast<KeyHandlerCtrlEnter>(cfg.ctrlEnter)); break;
    case sAssociated: c.setAssociatedPhrasesEnabled(cfg.associated); break;
    case sHalfWidth: c.setHalfWidthPunctuationEnabled(cfg.halfWidth); break;
    case sConvert: c.setChineseConversionEnabled(cfg.convert); break;
    case sAnnotation: c.setBopomofoFontAnnotationSupportEnabled(cfg.annotation); break;
    case sRepeated: c.setRepeatedPunctuationToSelectCandidateEnabled(cfg.repeated); break;
    case sUsage: c.setCandidateUsageOrderEnabled(cfg.usage); break;
    case sSpaceChooses: c.setChooseCandidateUsingSpace(cfg.spaceChooses); break;
    case sKeys: c.setCandidateKeys(keys[cfg.keys]); break;
    case sKeyCount: c.setCandidateKeysCount(cfg.keyCount); break;
    case sVertical: c.setCandidateWindowVertical(cfg.vertical); break;
    case sAction: c.setSelectionAction(actions[cfg.action]); break;
    case sFont: c.setCandidateFontSize(cfg.font); break;
    case sBeep: c.setBeepOnError(cfg.beep); break;
    default: break;
  }
}

void applyConfig(InputController& controller, const Cfg& cfg) {
  for (int s = 0; s <= sBeep; ++s) applySetting(controller, cfg, static_cast<Setting>(s));
}

void toggleConversion(InputController& controller, bool) { controller.toggleChineseConversion(); }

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
