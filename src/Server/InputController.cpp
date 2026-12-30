// Copyright (c) 2026 and onwards The McBopomofo Authors.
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

#include "InputController.h"

#include <windows.h>

#include <array>
#include <utility>
#include <vector>

#include "Ipc.h"
#include "Log.h"
#include "UTFHelper.h"

namespace McBopomofo {

namespace {

McbKeyName ToRustKeyName(Key::KeyName name) {
  switch (name) {
    case Key::KeyName::LEFT:
      return kMcbKeyLeft;
    case Key::KeyName::RIGHT:
      return kMcbKeyRight;
    case Key::KeyName::UP:
      return kMcbKeyUp;
    case Key::KeyName::DOWN:
      return kMcbKeyDown;
    case Key::KeyName::HOME:
      return kMcbKeyHome;
    case Key::KeyName::END:
      return kMcbKeyEnd;
    case Key::KeyName::PAGE_UP:
      return kMcbKeyPageUp;
    case Key::KeyName::PAGE_DOWN:
      return kMcbKeyPageDown;
    case Key::KeyName::ASCII:
    case Key::KeyName::UNKNOWN:
      break;
  }
  return kMcbKeyOther;
}

McbKey ToRustKey(const Key& key) {
  return {key.ascii, ToRustKeyName(key.name), key.shiftPressed, key.ctrlPressed,
          key.isFromNumberPad};
}

IPC::CandidateSelectionStyle ToSelectionStyle(McbSelectionStyle style) {
  switch (style) {
    case kMcbSelectWithShiftDigits:
      return IPC::CandidateSelectionStyle::kShiftDigits;
    case kMcbSelectWithShiftReturn:
      return IPC::CandidateSelectionStyle::kShiftReturn;
    case kMcbSelectStandard:
      break;
  }
  return IPC::CandidateSelectionStyle::kStandard;
}

void LogOpenccFile(const char* kind, const std::filesystem::path& path) {
  FCITX_MCBOPOMOFO_INFO() << "OpenCC " << kind << " path: " << path.string()
                          << ", exists: " << std::filesystem::exists(path);
}

void LogOpenccFiles(const std::filesystem::path& openccDir) {
  LogOpenccFile("config", openccDir / "tw2s.json");
  for (const char* name : {"TSPhrases.ocd2", "TSCharacters.ocd2",
                           "TWVariantsRev.ocd2", "TWVariantsRevPhrases.ocd2"}) {
    LogOpenccFile("dictionary", openccDir / name);
  }
}

}  // namespace

InputController::InputController(LanguageDataHandle languageData,
                                 UIInterface* ui,
                                 const LocalizedStrings& strings)
    : languageData_(std::move(languageData)),
      ui_(ui),
      session_(mcb_session_new()) {
  mcb_session_set_messages(
      session_.get(),
      {ToSlice(strings.cursorBetweenSyllables),
       ToSlice(strings.syllablesRequired), ToSlice(strings.syllablesMaximum),
       ToSlice(strings.phraseAlreadyExists),
       ToSlice(strings.pressEnterToAddThePhrase),
       ToSlice(strings.markingNotAvailable),
       ToSlice(strings.fontAnnotationTooltip),
       ToSlice(strings.fontAnnotationTooltipAdvanced), ToSlice(strings.boost),
       ToSlice(strings.exclude), ToSlice(strings.cancel),
       ToSlice(strings.boostPrompt), ToSlice(strings.excludePrompt)});
  applySettings(settings_);
}

void InputController::setDataDirectory(const std::filesystem::path& dataDir) {
  try {
    const std::filesystem::path openccDir = dataDir / "opencc";
    LogOpenccFiles(openccDir);
    const std::string configPath = (openccDir / "tw2s.json").string();
    openccConverter_ = std::make_unique<opencc::SimpleConverter>(configPath);
    FCITX_MCBOPOMOFO_INFO()
        << "OpenCC initialized successfully from " << configPath;
    offerChineseConversion_();
  } catch (const std::exception& e) {
    FCITX_MCBOPOMOFO_ERROR() << "Failed to initialize OpenCC: " << e.what();
    openccConverter_.reset();
  }
}

void InputController::offerChineseConversion_() {
  mcb_language_data_set_converter(languageData_.get(),
                                  {&convertToSimplified_, this});
  FCITX_MCBOPOMOFO_INFO() << "Chinese conversion is available.";
}

void InputController::convertToSimplified_(void* controller, McbUtf8Slice text,
                                           McbTextReceiver output) {
  auto& self = *static_cast<InputController*>(controller);
  std::string result = ToString(text);
  // An exception must not reach Rust; the text then stays unconverted.
  try {
    if (self.openccConverter_) {
      result = self.openccConverter_->Convert(result);
    }
  } catch (...) {
  }
  output.receive(output.context, ToSlice(result));
}

void InputController::setCandidateUsagePath(const std::filesystem::path& path) {
  const std::string utf8 = Utf16ToUtf8(path.wstring());
  mcb_session_set_usage_path(session_.get(), ToSlice(utf8));
}

void InputController::loadDictionaryServices(const std::string& jsonPath) {
  dictionaryServices_.load(jsonPath);
  const std::vector<std::string> names = dictionaryServices_.names();
  std::vector<McbUtf8Slice> slices;
  slices.reserve(names.size());
  for (const auto& name : names) {
    slices.push_back(ToSlice(name));
  }
  mcb_session_set_services(session_.get(), slices.data(), slices.size());
}

bool InputController::handleKey(const Key& key) {
  bool consumed = false;
  deliver_([&](McbEffectReceiver receiver) {
    consumed = mcb_session_press(session_.get(), languageData_.get(),
                                 ToRustKey(key), receiver);
  });
  return consumed;
}

void InputController::reset() {
  deliver_([&](McbEffectReceiver receiver) {
    mcb_session_reset(session_.get(), languageData_.get(), receiver);
  });
}

void InputController::selectCandidate(int index) {
  if (index < 0) {
    return;
  }
  deliver_([&](McbEffectReceiver receiver) {
    mcb_session_select(session_.get(), languageData_.get(),
                       static_cast<size_t>(index), receiver);
  });
}

void InputController::deliver_(
    const std::function<void(McbEffectReceiver)>& call) {
  std::vector<Effect> effects;
  call({[](void* context, McbEffect effect) {
          static_cast<std::vector<Effect>*>(context)->push_back(
              {effect.kind, ToString(effect.text), effect.service});
        },
        &effects});

  // The view is that of the last state, so one update after the rest is enough.
  bool redraw = false;
  for (const auto& effect : effects) {
    redraw = redraw || effect.kind == kMcbRedraw;
    perform_(effect);
  }
  if (redraw) {
    refreshUI();
  }
}

void InputController::perform_(const Effect& effect) {
  switch (effect.kind) {
    case kMcbClearUi:
      if (ui_) ui_->reset();
      break;
    case kMcbRedraw:
      // Left to deliver_.
      break;
    case kMcbCommit:
      if (ui_) ui_->commitString(effect.text);
      break;
    case kMcbBeep:
      if (settings_.beepOnError) {
        MessageBeep(MB_ICONHAND);
      }
      break;
    case kMcbLookUp:
      dictionaryServices_.lookup(effect.text, effect.service);
      break;
    case kMcbUsageNotSaved:
      FCITX_MCBOPOMOFO_WARN() << "Failed to save candidate usage";
      break;
  }
}

void InputController::applySettings(const McbSettings& settings) {
  settings_ = settings;
  deliver_([&](McbEffectReceiver receiver) {
    mcb_session_configure(session_.get(), languageData_.get(), settings_,
                          receiver);
  });
}

void InputController::setCandidateWindowColors(
    const IPC::CandidateWindowColors& candidateWindowColors) {
  candidateWindowColors_ = candidateWindowColors;
}

void InputController::refreshUI() {
  if (ui_) {
    ui_->update(buildStateUpdatePayload_());
  }
}

int InputController::candidateIndex() const {
  return buildStateUpdatePayload_().candidateIndex;
}

IPC::StateUpdatePayload InputController::buildStateUpdatePayload_() const {
  IPC::StateUpdatePayload payload;
  payload.candidateFontSize = settings_.candidateFontSize;
  payload.candidateWindowVertical = settings_.verticalWindow;
  payload.candidateKeys = ToString(mcb_selection_keys(settings_.selectionKeys));
  payload.candidateKeysCount = static_cast<int>(settings_.pageSize);
  payload.candidateWindowColors = candidateWindowColors_;

  mcb_session_view(
      session_.get(),
      {[](void* context, McbView view) {
         auto& payload = *static_cast<IPC::StateUpdatePayload*>(context);
         payload.composingBuffer = ToString(view.text);
         payload.cursorIndex = view.cursor;
         payload.tooltip = ToString(view.tooltip);
         payload.hint = ToString(view.hint);
         payload.markStart = view.markStart;
         payload.markEnd = view.markEnd;
         payload.candidateIndex = view.highlight;
         payload.selectionStyle = ToSelectionStyle(view.selectionStyle);
         payload.forceVertical = view.forceVertical;
       },
       &payload},
      AppendTo(payload.candidates));

  FCITX_MCBOPOMOFO_INFO() << "Server buildStateUpdatePayload composingLen="
                          << payload.composingBuffer.size()
                          << " cursorIndex=" << payload.cursorIndex
                          << " candidateCount=" << payload.candidates.size()
                          << " candidateIndex=" << payload.candidateIndex
                          << " tooltipLen=" << payload.tooltip.size()
                          << " forceVertical=" << payload.forceVertical;

  return payload;
}

}  // namespace McBopomofo
