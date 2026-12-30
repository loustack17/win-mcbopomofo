"""fault.py NAME TREE OUT: a copy of TREE/src with one small deliberate bug."""
import os, shutil, sys

FAULTS = {
    'tab': ('KeyHandler.cpp', 'composition_.cycleCandidate(isShiftPressed,', 'composition_.cycleCandidate(!isShiftPressed,'),
    'page': ('InputController.cpp', 'page = page > 0 ? page - 1 : totalPages - 1;', 'page = page > 0 ? page - 1 : 0;'),
    'highlight': ('InputController.cpp', '  int newCandidateCount = CandidateCount(newState.get());\n  if (IsCandidateState(newState.get())) {',
                  '  int newCandidateCount = CandidateCount(newState.get());\n  if (dynamic_cast<InputStates::SelectingDictionary*>(newState.get())) candidateIndex_ = 0;\n  if (IsCandidateState(newState.get())) {'),
    'beep': ('KeyHandler.cpp', '      // Punctuation ignored if a bopomofo reading is active..\n      errorCallback();', '      // Punctuation ignored if a bopomofo reading is active..'),
    'cancel': ('KeyHandler.cpp', '  composition_.setCursor(originalCursor > 0 ? originalCursor - 1 : 0);', '  composition_.setCursor(originalCursor);'),
    'consumed': ('KeyHandler.cpp', '  if (composition_.isEmpty()) {\n    return false;\n  }\n\n  if (dynamic_cast<InputStates::Inputting*>(state) == nullptr ||',
                 '  if (composition_.isEmpty()) {\n    return true;\n  }\n\n  if (dynamic_cast<InputStates::Inputting*>(state) == nullptr ||'),
    'marking': ('KeyHandler.cpp', 'composition_.cursor() < marking->markStartGridCursorIndex) {', 'composition_.cursor() < marking->markStartGridCursorIndex && false) {'),
    'usage': ('KeyHandler.cpp', '    composition_.recordSelection(candidate);', '    if (candidate.value.size() > 3) composition_.recordSelection(candidate);'),
}

name, tree, out = sys.argv[1], sys.argv[2], sys.argv[3]
file, old, new = FAULTS[name]
shutil.rmtree(out, ignore_errors=True)
shutil.copytree(os.path.join(tree, 'src'), os.path.join(out, 'src'))
path = os.path.join(out, 'src/Server', file)
text = open(path, encoding='utf-8').read()
assert text.count(old) == 1, (name, text.count(old))
open(path, 'w', encoding='utf-8').write(text.replace(old, new))
