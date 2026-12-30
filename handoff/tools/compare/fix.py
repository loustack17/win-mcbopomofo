"""fix.py TREE OUT: copies TREE/src to OUT/src and fixes F1..F10 there.

mcb_fix(n) records, for the comparison only, that fix n made this event differ
from the old behaviour: n is the F number, 11 is the hidden part of F5 (the
remembered cursor after Cancel)."""
import os, shutil, sys

tree, out = sys.argv[1], sys.argv[2]
shutil.rmtree(out, ignore_errors=True)
shutil.copytree(os.path.join(tree, 'src'), os.path.join(out, 'src'))


def sub(name, old, new):
    path = os.path.join(out, 'src/Server', name)
    text = open(path, encoding='utf-8').read()
    assert text.count(old) == 1, (name, old, text.count(old))
    open(path, 'w', encoding='utf-8').write(text.replace(old, new))


C = 'InputController.cpp'
H = 'InputController.h'
sub(H, '  int candidateIndex_ = -1;\n  std::string candidateKeys_',
    '  void restoreHighlight_(int index, int today);\n  int menuReturnIndex_ = 0;\n'
    '  int candidateIndex_ = -1;\n  std::string candidateKeys_')
sub(C, 'namespace McBopomofo {\n\nnamespace {',
    'extern "C" void mcb_fix(int);\n\nnamespace McBopomofo {\n\nnamespace {')

# F1: a newly opened list starts at its first item; a commit drops the highlight.
sub(C, '    if (ui_) ui_->commitString(commitText);\n    newState = std::make_unique<InputStates::Empty>();\n'
       '    currentState_ = std::move(newState);\n    notifyUI_();',
    '    if (ui_) ui_->commitString(commitText);\n    newState = std::make_unique<InputStates::Empty>();\n'
    '    currentState_ = std::move(newState);\n    if (candidateIndex_ != -1) mcb_fix(1);\n'
    '    candidateIndex_ = -1;\n    notifyUI_();')
sub(C, '''    if (candidateIndex_ < 0 || candidateIndex_ >= newCandidateCount) {
      candidateIndex_ = newCandidateCount > 0 ? 0 : -1;
    }''',
    '''    const int today = candidateIndex_ < 0 || candidateIndex_ >= newCandidateCount
                          ? (newCandidateCount > 0 ? 0 : -1)
                          : candidateIndex_;
    const bool typingMore =
        (dynamic_cast<InputStates::NumberInput*>(previousState.get()) &&
         dynamic_cast<InputStates::NumberInput*>(newState.get())) ||
        (dynamic_cast<InputStates::IcuTransformInput*>(previousState.get()) &&
         dynamic_cast<InputStates::IcuTransformInput*>(newState.get()));
    candidateIndex_ = typingMore ? today : (newCandidateCount > 0 ? 0 : -1);
    if (candidateIndex_ != today) mcb_fix(1);''')
sub(C, 'void InputController::reset() {',
    '''void InputController::restoreHighlight_(int index, int today) {
  const int count = CandidateCount(currentState_.get());
  if (count <= 0 || index < 0 || index >= count) return;
  if (today < 0 || today >= count) today = 0;
  if (index != today) mcb_fix(1);
  candidateIndex_ = index;
  notifyUI_();
}

void InputController::reset() {''')

# Esc/Backspace from the dictionary menu, the boost/exclude menu and the phrases.
sub(C, '      stateCallback(std::move(selecting->previousState));\n      return true;',
    '      const int back = static_cast<int>(selecting->selectedCandidateIndex);\n'
    '      const int today = candidateIndex_;\n'
    '      stateCallback(std::move(selecting->previousState));\n'
    '      restoreHighlight_(back, today);\n      return true;')
sub(C, '''        stateCallback(std::make_unique<InputStates::ChoosingCandidate>(
            *previousChoosing));
      } else {
        stateCallback(std::make_unique<InputStates::EmptyIgnoringPrevious>());
      }
      return true;
    }

    if (associated != nullptr) {''',
    '''        const int today = candidateIndex_;
        stateCallback(std::make_unique<InputStates::ChoosingCandidate>(
            *previousChoosing));
        restoreHighlight_(menuReturnIndex_, today);
      } else {
        stateCallback(std::make_unique<InputStates::EmptyIgnoringPrevious>());
      }
      return true;
    }

    if (associated != nullptr) {''')
sub(C, '''                  associated->previousState.get())) {
        stateCallback(std::make_unique<InputStates::ChoosingCandidate>(
            *previousChoosing));''',
    '''                  associated->previousState.get())) {
        const int back = static_cast<int>(associated->selectedCandidateIndex);
        const int today = candidateIndex_;
        stateCallback(std::make_unique<InputStates::ChoosingCandidate>(
            *previousChoosing));
        restoreHighlight_(back, today);''')
# After a look-up the menu returns to the list below it.
sub(C, '      stateCallback(std::move(selecting->previousState));\n    }\n    return;',
    '      const int back = static_cast<int>(selecting->selectedCandidateIndex);\n'
    '      const int today = candidateIndex_;\n'
    '      stateCallback(std::move(selecting->previousState));\n'
    '      restoreHighlight_(back, today);\n    }\n    return;')

# F1 and F5: the menu remembers the highlight; confirming restores the cursor;
# Cancel returns as Esc does.
sub(C, '''              [this, reading = candidate.reading, value = candidate.value,
               stateCallback]() {
                keyHandler_->boostPhrase(reading, value);
                stateCallback''',
    '''              [this, reading = candidate.reading, value = candidate.value,
               cursor = choosing->originalCursor, stateCallback]() {
                keyHandler_->boostPhrase(reading, value);
                if (keyHandler_->candidateCursorIndex() != cursor) mcb_fix(5);
                keyHandler_->setCandidateCursorIndex(cursor);
                stateCallback''')
sub(C, '''              [this, reading = candidate.reading, value = candidate.value,
               stateCallback]() {
                keyHandler_->excludePhrase(reading, value);
                stateCallback''',
    '''              [this, reading = candidate.reading, value = candidate.value,
               cursor = choosing->originalCursor, stateCallback]() {
                keyHandler_->excludePhrase(reading, value);
                if (keyHandler_->candidateCursorIndex() != cursor) mcb_fix(5);
                keyHandler_->setCandidateCursorIndex(cursor);
                stateCallback''')
sub(C, '''            localizedStrings_->cancel(), [this, stateCallback]() {
              auto inputting = keyHandler_->buildInputtingState();
              auto newChoosing = keyHandler_->buildChoosingCandidateState(
                  inputting.get(), keyHandler_->candidateCursorIndex());
              stateCallback(std::move(newChoosing));
            });''',
    '''            localizedStrings_->cancel(), [this, stateCallback]() {
              auto* menu = dynamic_cast<InputStates::CustomMenu*>(
                  currentState_.get());
              auto* below = dynamic_cast<InputStates::ChoosingCandidate*>(
                  menu->previousState.get());
              if (below->originalCursor != keyHandler_->candidateCursorIndex()) {
                mcb_fix(11);
              }
              const int today = candidateIndex_;
              // The transition destroys this closure.
              auto* self = this;
              stateCallback(
                  std::make_unique<InputStates::ChoosingCandidate>(*below));
              self->restoreHighlight_(self->menuReturnIndex_, today);
            });''')
sub(C, '        stateCallback(std::move(menu));',
    '        menuReturnIndex_ = candidateIndex_;\n        stateCallback(std::move(menu));')

# F2: the window numbers the items of the page. (MCB_F2_WITHIN_PAGE=1 also
# ignores digits beyond the page size.)
sub(C, '''    int actualIndex = useShiftKey ? selectionIndex
                                  : (candidateIndex_ / candidateKeysCount_) *
                                            candidateKeysCount_ +
                                        selectionIndex;
    if (actualIndex < count) {''',
    '''    int actualIndex = (candidateIndex_ / candidateKeysCount_) *
                          candidateKeysCount_ +
                      selectionIndex;
    if (useShiftKey && actualIndex != selectionIndex) mcb_fix(2);
#ifdef MCB_F2_WITHIN_PAGE
    if (useShiftKey && selectionIndex >= candidateKeysCount_) {
      if (selectionIndex < count) mcb_fix(2);
      actualIndex = count;
    }
#endif
    if (actualIndex < count) {''')

# F3: the number and transliteration modes commit nothing on reset.
sub(C, '''  keyHandler_->reset();
  auto empty = std::make_unique<InputStates::Empty>();
  this->enterNewState_''',
    '''  keyHandler_->reset();
  std::unique_ptr<InputState> empty = std::make_unique<InputStates::Empty>();
  if (dynamic_cast<InputStates::NumberInput*>(currentState_.get()) ||
      dynamic_cast<InputStates::IcuTransformInput*>(currentState_.get()) ||
      withdrawn) {
    if (!withdrawn) mcb_fix(3);
    empty = std::make_unique<InputStates::EmptyIgnoringPrevious>();
  }
  this->enterNewState_''')

K = 'KeyHandler.cpp'
sub(K, 'namespace McBopomofo {\n\nconstexpr char kPunctuationListKey',
    'extern "C" void mcb_fix(int);\n\nnamespace McBopomofo {\n\nconstexpr char kPunctuationListKey')
# F4: the second backtick removes the list reading, then acts as Ctrl+\.
sub(K, '''  if (key.ascii == '`') {
    auto newState''',
    '''  if (key.ascii == '`') {
    mcb_fix(4);
    composition_.deleteCandidateReading();
    stateCallback(buildInputtingState());
    stateCallback(std::make_unique<InputStates::Empty>());
    reset();
    auto newState''')
# F6: no services, no menu.
sub(K, '''  // Question key
  if (key.ascii == '?') {
    auto* marking = dynamic_cast<InputStates::Marking*>(state);
    if (marking != nullptr) {''',
    '''  // Question key
  if (key.ascii == '?') {
    auto* marking = dynamic_cast<InputStates::Marking*>(state);
    if (marking != nullptr && !dictionaryServices_.hasServices()) {
      mcb_fix(6);
      errorCallback();
      return true;
    }
    if (marking != nullptr) {''')

# F7: what the punctuation list shows as composed was not chosen.
sub(C, '''void InputController::reset() {
  candidateIndex_ = -1;
  keyHandler_->reset();''',
    '''void InputController::reset() {
  candidateIndex_ = -1;
  bool withdrawn = false;
  if (dynamic_cast<InputStates::ChoosingPunctuationList*>(currentState_.get())) {
    mcb_fix(7);
    keyHandler_->withdrawCandidateReading();
    currentState_ = keyHandler_->buildInputtingState();
  }
  keyHandler_->reset();''')
sub('KeyHandler.h', '  void reset();\n', '''  void reset();
  void withdrawCandidateReading() { composition_.deleteCandidateReading(); }
''')

# F8: a space cannot end an unfinished reading.
sub(K, '''    composition_.insert(" ");''', '''    if (!composition_.readingState().isEmpty) {
      mcb_fix(8);
      errorCallback();
      stateCallback(buildInputtingState());
      return true;
    }
    composition_.insert(" ");''')

# F9: an unasked hint never beeps.
sub(K, '''  if (cursor < 1) {
    errorCallback();''', '''  if (cursor < 1) {
    if (!autoTriggered) errorCallback(); else mcb_fix(9);''')
sub(K, '''      case kMcbNoWordBeforeCursor:
        errorCallback();''', '''      case kMcbNoWordBeforeCursor:
        if (!autoTriggered) errorCallback(); else mcb_fix(9);''')

# F10: '?' on a word without dictionaries beeps.
sub(C, '''      if (dictionaryServices != nullptr && dictionaryServices->hasServices()) {''',
    '''      if (!dictionaryServices->hasServices() &&
          !HasInvalidDictionaryPrefix(
              choosing->candidates[candidateIndex_].reading)) {
        mcb_fix(10);
        errorCallback();
      }
      if (dictionaryServices != nullptr && dictionaryServices->hasServices()) {''')
