// Short scripted checks of F1..F6. Each line states the fixed behaviour; the
// verdict is FAIL when the tree does something else.
struct Script {
  World& world;
  Session s;
  std::string committed;
  Script(World& w, const char* name, bool services = true) : world(w) {
    w.start(s, name, services);
    s.cfg = Cfg();
    s.applyAll();
  }
  void run(const Ev& e) {
    s.run(e);
    committed += s.ui.state.commitString;
  }
  void set(int setting, int value) { run(Set(setting, value)); }
  void keys(const char* text) { for (; *text; ++text) run(C(*text)); }
  void feature(int which) { run(CtrlBackslash()); run(Click(which)); }
  int index() const { return s.c->candidateIndex(); }
  const IPC::StateUpdatePayload& p() const { return s.ui.state; }
  std::string show() const {
    std::string out = "buffer=[" + p().composingBuffer + "] cursor=" + std::to_string(p().cursorIndex) +
                      " highlight=" + std::to_string(index()) + " candidates=" + std::to_string(p().candidates.size());
    for (size_t i = 0; i < p().candidates.size() && i < 3; ++i) out += " " + p().candidates[i];
    return out + " committed=[" + committed + "]";
  }
};

static int g_failed = 0;
static void check(const char* id, const char* expected, bool ok, const std::string& got) {
  printf("%s %s: %s\n        got: %s\n", ok ? "PASS" : "FAIL", id, expected, got.c_str());
  g_failed += !ok;
}

static int scenarios(const std::string& dir) {
  World w(dir);
  auto twoWords = [](Script& t) { t.keys("su3cl3"); t.run(Space()); };
  // Two user phrases make the third candidate a phrase, which '+' and '-' accept.
  auto phrases = [](Script& t) {
    for (const char* value : {"\xE7\x94\xB2\xE7\x94\xB2", "\xE4\xB9\x99\xE4\xB9\x99"}) {
      Ev e = Simple(Ev::kOddPhrase);
      e.s = std::string(value) + " \xE3\x84\x8B\xE3\x84\xA7\xCB\x87-\xE3\x84\x8F\xE3\x84\xA0\xCB\x87";
      t.run(e);
    }
  };
  auto third = [&](Script& t) { phrases(t); twoWords(t); t.run(Nav(VK_RIGHT)); t.run(Nav(VK_RIGHT)); };
  {
    Script t(w, "f1a"); phrases(t); twoWords(t); t.run(Nav(VK_RIGHT)); t.run(C('+'));
    check("F1a", "candidate 2 highlighted, then '+': the boost menu starts on its first item (boost)", t.index() == 0, t.show());
  }
  {
    Script t(w, "f1b"); third(t); t.run(C('+')); t.run(Esc());
    check("F1b", "Esc from the boost menu: the list is back with candidate 3 highlighted (index 2)", t.index() == 2 && t.p().candidates.size() > 2, t.show());
  }
  {
    Script t(w, "f1c"); third(t); t.run(C('-')); t.run(Nav(VK_RIGHT)); t.run(Enter());
    check("F1c", "Cancel entry of the exclude menu: list back with index 2", t.index() == 2 && t.p().candidates.size() > 2, t.show());
  }
  {
    int target = -1, listSize = 0;
    {
      Script u(w, "f1d0"); u.keys("su3"); u.run(Space());
      listSize = static_cast<int>(u.p().candidates.size());
    }
    auto highlight = [&](Script& u, int i) {
      u.keys("su3"); u.run(Space());
      for (int k = 0; k < i; ++k) u.run(Nav(VK_RIGHT));
    };
    for (int i = listSize - 1; i >= 1; --i) {
      Script u(w, "f1d1"); highlight(u, i); u.run(Enter(true));
      if (!u.p().hint.empty()) { target = i; break; }
    }
    const std::string n = std::to_string(target + 1);
    Script t(w, "f1d"); highlight(t, target); t.run(Enter(true));
    check("F1d", ("Shift+Enter on candidate " + n + ": the associated phrases start at index 0").c_str(),
          target > 0 && !t.p().hint.empty() && t.index() == 0, t.show());
    t.run(Nav(VK_END)); t.run(Esc());
    check("F1e", "then End, Esc: the candidate list is back on that candidate", t.index() == target, t.show());
  }
  {
    Script t(w, "f1f"); third(t); t.run(C('?'));
    const int menu = t.index();
    const std::string opened = t.show();
    t.run(Nav(VK_END));
    t.run(Esc());
    check("F1f", "'?' on candidate 3: dictionary menu starts at index 0", menu == 0, opened);
    check("F1f'", "End in the dictionary menu, Esc: list back with index 2", t.index() == 2, t.show());
  }
  {
    Script t(w, "f1g"); third(t); t.run(C('?')); t.run(Nav(VK_DOWN)); t.run(Enter());
    check("F1g", "after a dictionary look-up the list below is back with index 2", t.index() == 2 && t.p().candidates.size() > 2, t.show() + g_effects);
  }
  {
    Script t(w, "f1h"); t.feature(2); t.keys("12"); t.run(Nav(VK_DOWN)); t.run(Nav(VK_DOWN)); t.run(Enter());
    check("F1h", "committing number candidate 3 leaves no highlight (index -1)", t.index() == -1 && !t.committed.empty(), t.show());
  }
  {
    Script t(w, "f1i"); t.feature(2); t.keys("12"); t.run(Nav(VK_DOWN)); t.keys("3");
    check("F1i", "typing another digit keeps the highlighted number candidate (index 1; same as today)", t.index() == 1, t.show());
  }
  {
    Script t(w, "f2"); t.set(sKeyCount, 4); t.feature(2); t.keys("1234");
    const std::vector<std::string> list = t.p().candidates;
    t.run(Nav(VK_NEXT)); t.run(C('!'));
    check("F2", "4 candidates a page, page 2, Shift+1 (the exclamation key): commits the first item of page 2 (the fifth)",
          list.size() > 4 && t.committed == list[4], t.show() + " fifth=" + (list.size() > 4 ? list[4] : "?") + " first=" + (list.empty() ? "?" : list[0]));
  }
  {
    Script t(w, "f3a"); t.feature(2); t.keys("123"); t.run(Simple(Ev::kReset));
    check("F3a", "reset while typing a number commits nothing", t.committed.empty() && t.p().composingBuffer.empty(), t.show());
    Script u(w, "f3b"); u.feature(3); u.keys("ka"); u.run(Simple(Ev::kReset));
    check("F3b", "reset while typing a transliteration commits nothing", u.committed.empty() && u.p().composingBuffer.empty(), u.show());
  }
  {
    Script t(w, "f4a"); t.keys("su3"); t.run(C('`')); t.run(C('`'));
    check("F4a", "word, backtick, backtick: the word is committed and the feature menu opens",
          t.committed == "\xE4\xBD\xA0" && t.p().composingBuffer.empty() && t.p().candidates.size() == 4, t.show());
    t.run(Esc());
    check("F4a'", "then Esc: nothing is left composed", t.p().composingBuffer.empty() && t.p().candidates.empty(), t.show());
    Script u(w, "f4b"); u.run(C('`')); u.run(C('`')); u.run(Esc());
    check("F4b", "backtick, backtick, Esc on an empty composition: no stray punctuation mark", u.p().composingBuffer.empty() && u.committed.empty(), u.show());
    Script v(w, "f4c"); v.keys("su3"); v.run(C('`')); v.run(C('`')); v.run(Click(1)); v.run(Click(0)); v.keys("cl3");
    check("F4c", "after a date committed from that menu, the next word is composed alone",
          v.p().composingBuffer == "\xE5\xA5\xBD", v.show());
  }
  {
    Script t(w, "f5a"); t.set(sMoveCursor, 1); t.set(sAfter, 1); twoWords(t); t.run(C('+')); t.run(Enter());
    check("F5a", "move-cursor on, cursor at the end, boost confirmed: cursor back at the end (byte 6)", t.p().cursorIndex == 6, t.show());
    Script u(w, "f5b"); u.set(sMoveCursor, 1); u.set(sAfter, 1); twoWords(u); u.run(C('-')); u.run(Nav(VK_RIGHT)); u.run(Enter()); u.run(Esc());
    check("F5b", "Cancel in the menu, then Esc: cursor at the end (byte 6), as with Esc alone", u.p().cursorIndex == 6, u.show());
    Script x(w, "f5c"); x.set(sMoveCursor, 1); x.set(sAfter, 1); twoWords(x); x.run(C('-')); x.run(Enter());
    check("F5c", "exclude confirmed: cursor back at the end of the buffer",
          x.p().cursorIndex == static_cast<int>(x.p().composingBuffer.size()), x.show());
  }
  {
    Script t(w, "f6", false); t.keys("su3cl3"); t.run(Nav(VK_LEFT, true)); t.run(Nav(VK_LEFT, true));
    const std::string before = t.p().composingBuffer;
    const std::string tip = t.p().tooltip;
    t.run(C('?'));
    const bool beeped = g_beeps > 0;
    check("F6", "no dictionary services, '?' on a marked phrase: beeps and stays marking",
          beeped && t.p().composingBuffer == before && t.p().tooltip == tip && !t.p().forceVertical,
          t.show() + " beep=" + std::to_string(beeped) + " forceVertical=" + std::to_string(t.p().forceVertical) + " tip=" + t.p().tooltip);
  }
  {
    Script t(w, "f7a"); t.keys("su3"); t.run(C('`')); t.run(Simple(Ev::kReset));
    check("F7a", "word, punctuation list, reset: only the word is committed", t.committed == "\xE4\xBD\xA0", t.show());
    Script u(w, "f7b"); u.run(C('`')); u.run(Simple(Ev::kReset));
    check("F7b", "punctuation list alone, reset: nothing is committed", u.committed.empty(), u.show());
    Script v(w, "f7c"); v.set(sMode, 1); v.run(C('`')); v.run(Simple(Ev::kReset));
    check("F7c", "Plain Bopomofo, punctuation list, reset: nothing is committed", v.committed.empty(), v.show());
  }
  {
    Script t(w, "f8a"); t.keys("s"); t.run(Space(true));
    bool beeped = g_beeps > 0;
    check("F8a", "Shift+Space over an unfinished reading: beep, the reading stays, nothing committed",
          beeped && t.committed.empty() && t.p().composingBuffer == "\xE3\x84\x8B", t.show() + " beep=" + std::to_string(beeped));
    Script u(w, "f8b"); u.set(sSpaceChooses, 0); u.keys("su3s"); u.run(K(VK_SPACE, 32, false, true));
    beeped = g_beeps > 0;
    check("F8b", "Space-chooses off, Ctrl+Space over an unfinished reading after a word: the same",
          beeped && u.committed.empty() && u.p().composingBuffer == "\xE4\xBD\xA0\xE3\x84\x8B", u.show() + " beep=" + std::to_string(beeped));
  }
  {
    Script t(w, "f9"); t.set(sAssociated, 1);
    Ev e = Simple(Ev::kOddPhrase);
    e.s = "a \xE3\x84\x8B\xE3\x84\xA7\xCB\x87-\xE3\x84\x8F\xE3\x84\xA0\xCB\x87";
    t.run(e); t.keys("su3cl"); t.run(C('3'));
    const bool beeped = g_beeps > 0;
    check("F9", "a one-character word read with two syllables is composed, hints on: no beep",
          !beeped && t.p().composingBuffer == "a", t.show() + " beep=" + std::to_string(beeped));
  }
  {
    Script t(w, "f10", false); t.keys("su3"); t.run(Space());
    const size_t n = t.p().candidates.size();
    t.run(C('?'));
    bool beeped = g_beeps > 0;
    check("F10a", "no dictionaries, '?' on a candidate: beeps, the list stays", beeped && t.p().candidates.size() == n, t.show() + " beep=" + std::to_string(beeped));
    Script u(w, "f10b", false); u.set(sRepeated, 1); u.run(C('<')); u.run(Space());
    const bool listed = !u.p().candidates.empty();
    u.run(C('?'));
    beeped = g_beeps > 0;
    check("F10b", "no dictionaries, '?' on a symbol candidate: stays silent (same as today)", listed && !beeped, u.show() + " beep=" + std::to_string(beeped));
  }
  // Observations outside F1..F10: printed, not judged. old-fixed and new should agree.
  {
    Script t(w, "n1"); t.set(sAssociated, 1); t.keys("su3");
    const std::string shown = t.show();
    t.run(Click(1));
    printf("NOTE N1 auto-associated shows one phrase; click index 1: before {%s}\n        after {%s}\n", shown.c_str(), t.show().c_str());
  }
  {
    Script t(w, "n2"); t.set(sKeys, 1); t.set(sAction, 1); t.keys("su3"); t.run(Space());
    t.run(C('j'));
    printf("NOTE N2 keys asdfghjkl with JK movement: 'j' (label of item 7): {%s}\n", t.show().c_str());
  }
  {
    Script t(w, "n3"); t.keys("su3"); t.set(sMode, 1); t.keys("su3");
    if (!t.p().candidates.empty()) t.run(C('1'));
    printf("NOTE N3 compose 你, switch to plain Bopomofo, type 你 and pick the first candidate: {%s}\n", t.show().c_str());
  }
  {
    Script t(w, "n4"); t.keys("su3"); t.run(K(0, 'c', false, true));
    printf("NOTE N4 Ctrl+C while composing: consumed=%d {%s}\n", t.s.consumed, t.show().c_str());
  }
  printf("failed %d\n", g_failed);
  return g_failed ? 1 : 0;
}
