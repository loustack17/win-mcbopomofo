// Random and scripted sessions through InputController's public API.
//   driver random DATA STROKES firstSeed seeds eventsPerSeed marksFile
//   driver scenarios DATA
// stdout: one record per event (the compared trace). stderr: counters.
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

#include <array>

#include "KeyboardLayout.h"
#include "adapter.h"
#include "pool.h"
#include <windows.h>

using namespace McBopomofo;
using harness::Env;

// ---------------------------------------------------------------- fixed clock
static double g_now = 1700000000.0;
extern "C" int clock_gettime(clockid_t, struct timespec* t) noexcept {
  t->tv_sec = static_cast<time_t>(g_now);
  t->tv_nsec = static_cast<long>((g_now - static_cast<time_t>(g_now)) * 1e9);
  return 0;
}
extern "C" int gettimeofday(struct timeval* t, void*) noexcept {
  t->tv_sec = static_cast<time_t>(g_now);
  t->tv_usec = 0;
  return 0;
}
extern "C" time_t time(time_t* out) noexcept {
  if (out) *out = static_cast<time_t>(g_now);
  return static_cast<time_t>(g_now);
}

// ---------------------------------------------------------------- side effects
static std::string g_effects;
static int g_beeps = 0;
static unsigned g_marks = 0;  // set only by the patched (fixed) copy
extern "C" void mcb_beep() { ++g_beeps; }
extern "C" void mcb_open_url(const wchar_t* url) {
  std::string out;
  for (; *url; ++url) out += static_cast<char>(*url);
  g_effects += "  lookup " + out + "\n";
}
extern "C" void mcb_fix(int fix) { g_marks |= 1u << fix; }

static std::map<std::string, size_t> g_count;
static std::map<std::string, std::string> g_first;  // first place a suspicious thing was seen
static void hit(const std::string& name) { ++g_count[name]; }

// ---------------------------------------------------------------- user files
static std::string readFile(const std::filesystem::path& path) {
  std::ifstream in(path, std::ios::binary);
  return {std::istreambuf_iterator<char>(in), {}};
}

// Written from outside, as by the user in an editor; the trees notice by the
// modification time.
static void writeFile(const std::filesystem::path& path, const std::string& text) {
  std::ofstream(path, std::ios::binary) << text;
  harness::stampFile(path);
}

struct UserFiles {
  std::string phrases, excluded;
  static UserFiles read(const std::filesystem::path& directory) {
    return {readFile(directory / "user.txt"), readFile(directory / "exclude.txt")};
  }
};

// The phrase edits an event made, as the lines that are new in a file.
static std::string addedLines(const char* what, const std::string& before, const std::string& after) {
  std::multiset<std::string> old;
  std::istringstream was(before), is(after);
  std::string line, out;
  while (std::getline(was, line)) old.insert(line);
  while (std::getline(is, line)) {
    const auto found = old.find(line);
    if (found != old.end()) {
      old.erase(found);
      continue;
    }
    const size_t space = line.rfind(' ');
    out += std::string("  ") + what + " " + line.substr(space + 1) + " " + line.substr(0, space) + "\n";
    hit(std::string("phrase-") + what);
  }
  return out;
}

// The server's UI object (main.cpp).
struct Ui : UIInterface {
  IPC::StateUpdatePayload state;
  void reset() override {
    std::string commit = state.commitString;
    state = IPC::StateUpdatePayload();
    state.commitString = commit;
  }
  void commitString(const std::string& text) override { state.commitString += text; }
  void update(const IPC::StateUpdatePayload& next) override {
    std::string commit = state.commitString;
    state = next;
    state.commitString = commit;
  }
};

static uint64_t fnv(const std::string& s, uint64_t h = 1469598103934665603ull) {
  for (unsigned char c : s) h = (h ^ c) * 1099511628211ull;
  return (h ^ 0xff) * 1099511628211ull;
}

// ---------------------------------------------------------------- settings
struct Cfg {
  int mode = 0, layout = 0, after = 0, moveCursor = 0, lower = 0, escClears = 0, shiftEnter = 1, ctrlEnter = 0,
      associated = 0, halfWidth = 0, convert = 0, annotation = 0, repeated = 0, usage = 0, spaceChooses = 1,
      keys = 0, keyCount = 9, vertical = 0, action = 0, font = 16, beep = 1, color = 0, replacement = 0;
};
enum Setting {
  sMode, sLayout, sAfter, sMoveCursor, sLower, sEscClears, sShiftEnter, sCtrlEnter, sAssociated, sHalfWidth, sConvert,
  sAnnotation, sRepeated, sUsage, sSpaceChooses, sKeys, sKeyCount, sVertical, sAction, sFont, sBeep, sColor, sReplacement, sCount
};
static const char* kSettingName[] = {"mode", "layout", "after", "moveCursor", "lower", "escClears", "shiftEnter", "ctrlEnter",
  "associated", "halfWidth", "convert", "annotation", "repeated", "usage", "spaceChooses", "candidateKeys", "keyCount",
  "vertical", "selectionAction", "fontSize", "beep", "colors", "replacement"};
static int Cfg::* const kField[] = {&Cfg::mode, &Cfg::layout, &Cfg::after, &Cfg::moveCursor, &Cfg::lower, &Cfg::escClears,
  &Cfg::shiftEnter, &Cfg::ctrlEnter, &Cfg::associated, &Cfg::halfWidth, &Cfg::convert, &Cfg::annotation, &Cfg::repeated,
  &Cfg::usage, &Cfg::spaceChooses, &Cfg::keys, &Cfg::keyCount, &Cfg::vertical, &Cfg::action, &Cfg::font, &Cfg::beep,
  &Cfg::color, &Cfg::replacement};
static const KeyboardLayout kLayouts[] = {KeyboardLayout::Standard, KeyboardLayout::ETen, KeyboardLayout::Hsu,
                                          KeyboardLayout::ETen26, KeyboardLayout::IBM, KeyboardLayout::HanyuPinyin};
static const char* kKeys[] = {"123456789", "asdfghjkl", "asdfzxcvb", "bogus"};
static const char* kActions[] = {"None", "JK", "HL", "bogus"};

static int randomValue(Rng& r, int setting) {
  switch (setting) {
    case sMode: return r.chance(22);
    case sLayout: return static_cast<int>(r.below(6));
    case sAfter: case sMoveCursor: case sVertical: case sUsage: return r.chance(50);
    case sLower: return r.chance(30);
    case sEscClears: return r.chance(10);
    case sShiftEnter: return r.chance(85);
    case sCtrlEnter: return static_cast<int>(r.below(6));
    case sAssociated: return r.chance(55);
    case sHalfWidth: return r.chance(25);
    case sConvert: return r.chance(15);
    case sAnnotation: return r.chance(18);
    case sRepeated: return r.chance(30);
    case sSpaceChooses: return r.chance(75);
    case sKeys: return r.chance(80) ? static_cast<int>(r.below(3)) : 3;
    case sKeyCount: return r.chance(60) ? 9 : 3 + static_cast<int>(r.below(8));
    case sAction: return r.chance(45) ? 0 : 1 + static_cast<int>(r.below(3));
    case sFont: return 12 + static_cast<int>(r.below(12));
    case sBeep: return r.chance(85);
    case sColor: return static_cast<int>(r.below(3));
    case sReplacement: return r.chance(20);
  }
  return 0;
}

// ---------------------------------------------------------------- events
struct Ev {
  enum Kind { kKey, kClick, kReset, kRefresh, kSet, kApplyAll, kToggle, kRestart, kOddPhrase } kind = kKey;
  IPC::KeyEventPayload key{};
  int a = 0, b = 0;
  std::string s;
};

static Ev K(unsigned vk, unsigned ascii, bool shift = false, bool ctrl = false) {
  Ev e;
  e.key.vk = vk;
  e.key.ascii = ascii;
  e.key.shift = shift;
  e.key.ctrl = ctrl;
  return e;
}
static bool shifted(char c) {
  return (c >= 'A' && c <= 'Z') || (c && std::strchr("~!@#$%^&*()_+{}|:\"<>?", c));
}
static Ev C(char c) { return K(0, static_cast<unsigned char>(c), shifted(c)); }
static Ev Enter(bool shift = false, bool ctrl = false) { return K(VK_RETURN, 13, shift, ctrl); }
static Ev Esc() { return K(VK_ESCAPE, 27); }
static Ev Bksp() { return K(VK_BACK, 8); }
static Ev Del() { return K(VK_DELETE, 0); }
static Ev Space(bool shift = false) { return K(VK_SPACE, 32, shift); }
static Ev Tab(bool shift = false) { return K(VK_TAB, 9, shift); }
static Ev Nav(unsigned vk, bool shift = false) { return K(vk, 0, shift); }
static Ev CtrlBackslash() { return K(VK_OEM_5, 0, false, true); }
static Ev Click(int i) { Ev e; e.kind = Ev::kClick; e.a = i; return e; }
static Ev Simple(Ev::Kind k) { Ev e; e.kind = k; return e; }
static Ev Set(int setting, int value) { Ev e; e.kind = Ev::kSet; e.a = setting; e.b = value; return e; }

static std::string describe(const Ev& e) {
  char buf[96];
  switch (e.kind) {
    case Ev::kKey:
      snprintf(buf, sizeof buf, "key vk=%u ascii=%u(%c) shift=%d ctrl=%d", e.key.vk, e.key.ascii,
               e.key.ascii >= 33 && e.key.ascii < 127 ? static_cast<char>(e.key.ascii) : ' ', e.key.shift, e.key.ctrl);
      return buf;
    case Ev::kClick: snprintf(buf, sizeof buf, "click %d", e.a); return buf;
    case Ev::kReset: return "reset";
    case Ev::kRefresh: return "refreshUI";
    case Ev::kSet: snprintf(buf, sizeof buf, "set %s=%d", kSettingName[e.a], e.b); return buf;
    case Ev::kApplyAll: return "applyAllSettings";
    case Ev::kToggle: return "toggleChineseConversion";
    case Ev::kRestart: return "restart";
    case Ev::kOddPhrase: return "userPhraseFileEdited " + e.s;
  }
  return "?";
}

// ---------------------------------------------------------------- a session
struct Session {
  Env env;
  std::filesystem::path userDirectory;
  Ui ui;
  Cfg cfg;
  std::unique_ptr<InputController> c;
  std::string dataDir;
  bool consumed = false;

  void start() {
    c = harness::makeController(env);
    c->setDataDirectory(dataDir);
  }
  // Phrases are replaced exactly while the file is there.
  void offerReplacements(bool offered) {
    static const std::string replacements = "\xE4\xBD\xA0 \xE5\xA6\xB3\n\xE4\xBB\x96 \xE5\xA5\xB9\n\xE7\x9A\x84 \xE5\xBE\x97\n";
    const auto path = userDirectory / "phrases-replacement.txt";
    if (offered) writeFile(path, replacements);
    else std::filesystem::remove(path);
    harness::reloadUserFiles(*env.language);
  }
  void apply(int setting) {
    switch (setting) {
      case sMode: c->setInputMode(cfg.mode ? InputMode::PlainBopomofo : InputMode::McBopomofo); break;
      case sLayout: c->setKeyboardLayout(kLayouts[cfg.layout]); break;
      case sAfter: c->setSelectPhraseAfterCursorAsCandidate(cfg.after); break;
      case sMoveCursor: c->setMoveCursorAfterSelection(cfg.moveCursor); break;
      case sLower: c->setPutLowercaseLettersToComposingBuffer(cfg.lower); break;
      case sEscClears: c->setEscKeyClearsEntireComposingBuffer(cfg.escClears); break;
      case sShiftEnter: c->setShiftEnterEnabled(cfg.shiftEnter); break;
      case sCtrlEnter: c->setCtrlEnterKeyBehavior(static_cast<KeyHandlerCtrlEnter>(cfg.ctrlEnter)); break;
      case sAssociated: c->setAssociatedPhrasesEnabled(cfg.associated); break;
      case sHalfWidth: c->setHalfWidthPunctuationEnabled(cfg.halfWidth); break;
      case sConvert: c->setChineseConversionEnabled(cfg.convert); break;
      case sAnnotation: c->setBopomofoFontAnnotationSupportEnabled(cfg.annotation); break;
      case sRepeated: c->setRepeatedPunctuationToSelectCandidateEnabled(cfg.repeated); break;
      case sUsage: c->setCandidateUsageOrderEnabled(cfg.usage); break;
      case sSpaceChooses: c->setChooseCandidateUsingSpace(cfg.spaceChooses); break;
      case sKeys: c->setCandidateKeys(kKeys[cfg.keys]); break;
      case sKeyCount: c->setCandidateKeysCount(cfg.keyCount); break;
      case sVertical: c->setCandidateWindowVertical(cfg.vertical); break;
      case sAction: c->setSelectionAction(kActions[cfg.action]); break;
      case sFont: c->setCandidateFontSize(cfg.font); break;
      case sBeep: c->setBeepOnError(cfg.beep); break;
      case sColor: {
        IPC::CandidateWindowColors colors;
        colors.text += cfg.color;
        c->setCandidateWindowColors(colors);
        break;
      }
      case sReplacement: offerReplacements(cfg.replacement); break;
    }
  }
  void applyAll() {
    for (int s = 0; s < sCount; ++s) apply(s);
  }
  void run(const Ev& e) {
    ui.state.commitString.clear();  // main.cpp does this before every request
    g_effects.clear();
    g_beeps = 0;
    g_marks = 0;
    consumed = false;
    const UserFiles before = UserFiles::read(userDirectory);
    switch (e.kind) {
      case Ev::kKey: consumed = harness::pressKey(*c, e.key); break;
      case Ev::kClick: c->selectCandidate(e.a); break;
      case Ev::kReset: c->reset(); break;
      case Ev::kRefresh: c->refreshUI(); break;
      case Ev::kSet: cfg.*kField[e.a] = e.b; apply(e.a); break;
      case Ev::kApplyAll: applyAll(); break;
      case Ev::kToggle: harness::toggleConversion(*c, cfg.convert); cfg.convert = !cfg.convert; break;
      case Ev::kRestart: start(); applyAll(); c->refreshUI(); break;
      case Ev::kOddPhrase:
        writeFile(userDirectory / "user.txt", before.phrases + e.s + "\n");
        harness::reloadUserFiles(*env.language);
        return;
    }
    const UserFiles after = UserFiles::read(userDirectory);
    g_effects += addedLines("add", before.phrases, after.phrases);
    g_effects += addedLines("remove", before.excluded, after.excluded);
  }
  std::string record() const {
    const IPC::StateUpdatePayload& p = ui.state;
    std::string usage;
    {
      std::ifstream u(env.usagePath, std::ios::binary);
      usage.assign(std::istreambuf_iterator<char>(u), {});
    }
    uint64_t h = 1469598103934665603ull;
    for (auto& s : p.candidates) h = fnv(s, h);
    std::ostringstream o;
    o << "  consumed=" << consumed << " index=" << c->candidateIndex() << " conv=" << cfg.convert
      << " beep=" << (g_beeps > 0) << " commit=[" << p.commitString << "]\n"
      << "  buf=[" << p.composingBuffer << "] cursor=" << p.cursorIndex << " mark=" << p.markStart << "," << p.markEnd
      << " tip=[" << p.tooltip << "] hint=[" << p.hint << "]\n"
      << "  candidateIndex=" << p.candidateIndex << " style=" << static_cast<int>(p.selectionStyle) << " forceVertical="
      << p.forceVertical << " vertical=" << p.candidateWindowVertical << " keys=" << p.candidateKeys << "/"
      << p.candidateKeysCount << " font=" << p.candidateFontSize << " color=" << p.candidateWindowColors.text << ","
      << p.candidateWindowColors.background << "," << p.candidateWindowColors.border << ","
      << p.candidateWindowColors.highlightBackground << "," << p.candidateWindowColors.highlightText << "\n"
      << "  candidates n=" << p.candidates.size() << " h=" << h << " [";
    for (size_t i = 0; i < p.candidates.size() && i < 10; ++i) o << p.candidates[i] << "|";
    const UserFiles files = UserFiles::read(userDirectory);
    o << "]\n" << g_effects << "  usage=" << usage.size() << "/" << fnv(usage) << " user=" << files.phrases.size() << "/"
      << fnv(files.phrases) << " excluded=" << files.excluded.size() << "/" << fnv(files.excluded) << "\n";
    return o.str();
  }
};

// ---------------------------------------------------------------- coverage
static const char* kStates[] = {"Empty", "Inputting", "Choosing", "PunctuationList", "Marking", "Dictionary", "AssocAuto",
  "AssocOverChoosing", "AssocOverInputting", "AssocPlain", "Number", "Big5", "Transliteration", "Feature", "DateMenu",
  "BoostMenu", "ExcludeMenu"};

static bool starts(const std::string& s, const char* p) { return s.rfind(p, 0) == 0; }
static size_t codepoints(const std::string& s) {
  size_t n = 0;
  for (unsigned char ch : s) n += (ch & 0xC0) != 0x80;
  return n;
}

struct Before {
  std::string state, buf, tip;
  std::vector<std::string> candidates;
  int index = -1;
  bool forced = false, vertical = false;
};

static void cover(const Session& s, const Ev& e, const Before& b, const std::string& where) {
  const std::string after = harness::probeState(*s.c);
  const IPC::StateUpdatePayload& p = s.ui.state;
  const bool composing = !b.buf.empty();
  hit("state:" + after);
  if (g_beeps) hit("beep");
  if (p.commitString.size() && s.cfg.convert && p.commitString[0] == 'c') hit("converted-commit");
  if (starts(p.tooltip, "annot-pua")) hit("annotation-pua-tooltip");
  else if (p.tooltip.find("annot") != std::string::npos) hit("annotation-tooltip");
  if (p.tooltip.find("no-mark") != std::string::npos) hit("marking-unavailable-with-annotation");
  if (p.tooltip.find("need {") != std::string::npos) hit("marking-too-short");
  if (p.tooltip.find("max {") != std::string::npos) hit("marking-too-long");
  if (p.tooltip.find("exists") != std::string::npos) hit("marking-exists");
  if (p.tooltip.find("between {") != std::string::npos) hit("cursor-between-syllables");
  if (g_effects.find("lookup") != std::string::npos) hit("dictionary-lookup");

  // Suspicious behaviour, with the first place it was seen.
  auto odd = [&](const char* what) {
    const std::string cls = e.kind == Ev::kKey ? (e.key.vk == VK_RETURN ? "Enter" : e.key.ctrl ? "Ctrl" : e.key.vk == 0 ? "char" : "vk" + std::to_string(e.key.vk))
                                               : describe(e).substr(0, describe(e).find(' '));
    const std::string key = std::string("odd:") + what + "@" + b.state + "/" + cls;
    hit(key);
    if (!g_first.count(key)) g_first[key] = where + " " + describe(e) + " before=" + b.state + " after=" + after +
                                              " buf=[" + p.composingBuffer + "] commit=[" + p.commitString + "]";
  };
  if (p.commitString.find("[數字]") != std::string::npos || p.commitString.find("[文字轉換]") != std::string::npos ||
      p.commitString.find("[Big5") != std::string::npos) odd("mode-label-committed");
  if (!p.candidates.empty() && (s.c->candidateIndex() < 0 || s.c->candidateIndex() >= static_cast<int>(p.candidates.size())))
    odd("highlight-outside-list");
  if (p.candidates.empty() && s.c->candidateIndex() >= 0) odd("highlight-without-list");
  if (p.cursorIndex < 0 || p.cursorIndex > static_cast<int>(p.composingBuffer.size()) ||
      (p.cursorIndex < static_cast<int>(p.composingBuffer.size()) && (p.composingBuffer[p.cursorIndex] & 0xC0) == 0x80))
    odd("cursor-not-on-a-character");
  if (e.kind == Ev::kKey && !s.consumed && !p.composingBuffer.empty()) odd("key-passed-through-while-composing");
  if (b.state == "Empty" && after == "Inputting" && codepoints(p.composingBuffer) > 4 && e.kind == Ev::kKey)
    odd("hidden-composition-reappears");
  if (after == "Dictionary" && p.candidates.empty()) odd("empty-dictionary-menu");

  if (e.kind == Ev::kReset) hit("reset@" + b.state);
  if (e.kind == Ev::kSet && composing) {
    hit("setting-changed-mid-composition");
    if (e.a == sLayout) hit("layout-changed-mid-composition");
    if (e.a == sLayout && p.composingBuffer != b.buf) hit("layout-change-discards-reading");
  }
  if (e.kind == Ev::kApplyAll && composing) hit("all-settings-applied-mid-composition");
  if (e.kind == Ev::kToggle) hit("conversion-toggled");
  if (e.kind == Ev::kRestart) {
    std::ifstream u(s.env.usagePath);
    hit(u.peek() != EOF ? "restart-with-usage-file" : "restart");
  }
  if (e.kind == Ev::kClick) {
    const int n = static_cast<int>(b.candidates.size());
    if (e.a < 0) hit("click-negative");
    else if (e.a >= n) hit("click-out-of-range");
    else hit("click-in-range");
    if (b.state == "AssocAuto" && e.a >= 1 && after != "AssocAuto") hit("click-selects-hidden-associated-phrase");
    if (b.state == "Feature" && after != "Feature") hit("feature-picked-by-click");
  }

  const bool menu = b.state == "BoostMenu" || b.state == "ExcludeMenu";
  const unsigned vk = e.kind == Ev::kKey ? e.key.vk : 0;
  const unsigned a = e.kind == Ev::kKey ? e.key.ascii : 0;
  const bool enter = vk == VK_RETURN, shift = e.kind == Ev::kKey && e.key.shift, ctrl = e.kind == Ev::kKey && e.key.ctrl;
  const bool selects = (enter && !shift) || e.kind == Ev::kClick;
  const bool isList = !b.candidates.empty() && b.state != "AssocAuto";
  if (isList && e.kind == Ev::kKey) {
    const char* dir = b.forced ? "forced-vertical" : b.vertical ? "vertical" : "horizontal";
    if (vk == VK_HOME) hit("list-home");
    if (vk == VK_END) hit("list-end");
    if (vk == VK_SPACE) hit("list-space-page");
    if (vk == VK_PRIOR || vk == VK_NEXT) hit("list-page-keys");
    if (vk == VK_UP || vk == VK_DOWN || vk == VK_LEFT || vk == VK_RIGHT) {
      const bool paging = (b.forced || b.vertical) ? (vk == VK_LEFT || vk == VK_RIGHT) : (vk == VK_UP || vk == VK_DOWN);
      hit(std::string(paging ? "arrow-page-" : "arrow-highlight-") + dir);
    }
    const bool moved = s.c->candidateIndex() != b.index && after == b.state;
    const char low = static_cast<char>(std::tolower(static_cast<int>(a)));
    if (b.state == "Choosing" && moved && s.cfg.action == 1 && (low == 'j' || low == 'k')) hit("jk-moves-highlight");
    if (b.state == "Choosing" && moved && s.cfg.action == 2 && (low == 'h' || low == 'l')) hit("hl-moves-highlight");
    if (shift && b.index >= s.cfg.keyCount && a && std::strchr("!@#$%^&*(", static_cast<int>(a)) &&
        (b.state == "Number" || b.state == "Transliteration" || b.state == "AssocPlain"))
      hit("shift-digit-on-later-page");
  }
  if (b.state == "PunctuationList" && a == '`' && after == "Feature") hit("second-backtick-opens-feature-menu");
  if (b.state == "PunctuationList" && a != '`' && a > 32 && !(a >= '1' && a <= '9') && after != "PunctuationList") hit("punctuation-typed-from-list");
  if (b.state != "AssocAuto" && after == "AssocAuto") hit("associated-auto-shown");
  if (b.state == "AssocAuto" && vk == VK_TAB && after == "AssocOverInputting") hit("associated-expanded-with-tab");
  if (b.state == "AssocAuto" && enter && shift) hit("shift-enter-selects-auto-associated");
  if (b.state == "Inputting" && enter && shift && after == "AssocOverInputting") hit("shift-enter-from-composing");
  if (b.state == "Choosing" && enter && shift && after == "AssocOverChoosing") hit("shift-enter-from-candidates");
  if (b.state == "AssocOverChoosing" && (a == 27 || a == 8) && after == "Choosing") hit("associated-cancel-back-to-candidates");
  if (b.state == "AssocOverChoosing" && selects && after != b.state) hit("associated-selected-over-candidates");
  if (b.state == "AssocOverInputting" && selects && after != b.state) hit("associated-selected-over-composing");
  if (b.state == "AssocPlain" && (shift || e.kind == Ev::kClick) && !p.commitString.empty()) hit("plain-associated-selected");
  if (b.state == "Marking" && g_effects.find("  add ") != std::string::npos) hit("phrase-added-from-marking");
  if (b.state == "Marking" && enter && !ctrl && after == "Marking") hit("marking-refused");
  if (b.state == "BoostMenu" && g_effects.find("  add ") != std::string::npos) hit("boost-confirmed");
  if (b.state == "ExcludeMenu" && g_effects.find("  remove ") != std::string::npos) hit("exclude-confirmed");
  if (menu && (a == 27 || a == 8) && after == "Choosing") hit("menu-escaped");
  if (menu && selects && after == "Choosing") hit("menu-cancel-entry");
  if (b.state == "Marking" && after == "Dictionary") hit("dictionary-menu-from-marking");
  if (b.state == "Choosing" && after == "Dictionary") hit("dictionary-menu-from-candidates");
  if (b.state == "Dictionary" && (a == 27 || a == 8)) hit("dictionary-menu-escaped");
  if (b.state == "Marking" && a == '?' && s.env.dictionaryJson.empty()) hit("question-mark-without-services");
  if (!p.commitString.empty()) {
    if (b.state == "Big5") hit("big5-commit");
    if (b.state == "Number") hit("number-commit");
    if (b.state == "Transliteration") hit("transliteration-commit");
    if (b.state == "DateMenu") hit("date-commit");
  }
  if (enter && ctrl && b.state == "Inputting" && !s.cfg.mode) hit("ctrl-enter-form-" + std::to_string(s.cfg.ctrlEnter));
  if (s.cfg.halfWidth && a > 32 && a < 127 && std::ispunct(static_cast<int>(a)) && (b.state == "Empty" || b.state == "Inputting") &&
      (p.commitString + p.composingBuffer).find(static_cast<char>(a)) != std::string::npos)
    hit("half-width-punctuation");
  if (s.cfg.repeated && a > 32 && a < 127 && std::ispunct(static_cast<int>(a)) && b.state == "Inputting" && after == "Inputting" &&
      codepoints(p.composingBuffer) == codepoints(b.buf) && p.composingBuffer != b.buf)
    hit("repeated-punctuation-cycles");
  if (vk >= VK_NUMPAD0 && vk <= VK_DIVIDE && composing) hit("number-pad-while-composing");
  if (s.cfg.mode && b.state == "Choosing" && e.kind == Ev::kKey && !p.commitString.empty() && a > 32 && !(a >= '1' && a <= '9'))
    hit("plain-mode-auto-select");
}

// Every one of these must be reached.
static const char* kRequired[] = {
  "list-home", "list-end", "list-space-page", "list-page-keys",
  "arrow-page-horizontal", "arrow-page-vertical", "arrow-page-forced-vertical",
  "arrow-highlight-horizontal", "arrow-highlight-vertical", "arrow-highlight-forced-vertical",
  "jk-moves-highlight", "hl-moves-highlight", "shift-digit-on-later-page",
  "second-backtick-opens-feature-menu", "punctuation-typed-from-list",
  "associated-auto-shown", "associated-expanded-with-tab", "shift-enter-selects-auto-associated", "shift-enter-from-composing",
  "shift-enter-from-candidates", "associated-cancel-back-to-candidates", "associated-selected-over-candidates",
  "associated-selected-over-composing", "plain-associated-selected",
  "phrase-added-from-marking", "marking-refused", "marking-too-short", "marking-too-long", "marking-exists",
  "marking-unavailable-with-annotation", "boost-confirmed", "exclude-confirmed", "menu-escaped", "menu-cancel-entry",
  "dictionary-menu-from-marking", "dictionary-menu-from-candidates", "dictionary-menu-escaped", "dictionary-lookup",
  "question-mark-without-services", "feature-picked-by-click",
  "big5-commit", "number-commit", "transliteration-commit", "date-commit",
  "ctrl-enter-form-0", "ctrl-enter-form-1", "ctrl-enter-form-2", "ctrl-enter-form-3", "ctrl-enter-form-4", "ctrl-enter-form-5",
  "half-width-punctuation", "repeated-punctuation-cycles", "number-pad-while-composing",
  "annotation-tooltip", "annotation-pua-tooltip", "cursor-between-syllables",
  "setting-changed-mid-composition", "layout-changed-mid-composition", "layout-change-discards-reading",
  "all-settings-applied-mid-composition", "conversion-toggled", "converted-commit",
  "click-in-range", "click-out-of-range", "click-negative", "click-selects-hidden-associated-phrase",
  "plain-mode-auto-select", "restart-with-usage-file", "beep", "phrase-add", "phrase-remove"};

// ---------------------------------------------------------------- random typing
struct Generator {
  Rng rng;
  Session& s;
  std::vector<std::vector<std::string>>& favourite;
  std::map<int, std::map<std::string, std::string>>& strokes;
  std::deque<Ev> q;

  void push(const Ev& e) { q.push_back(e); }
  void type(const std::vector<std::string>& sentence) {
    auto& map = strokes[s.cfg.layout];
    for (auto& syllable : sentence) {
      auto it = map.find(syllable);
      if (it == map.end()) continue;
      for (char ch : it->second) push(ch == ' ' ? Space() : C(ch));
    }
  }
  void sentence() { type(rng.pick(favourite)); }
  char from(const char* set) { return set[rng.below(std::strlen(set))]; }
  void repeat(const Ev& e, size_t n) { while (n--) push(e); }

  Ev navigation() {
    static const unsigned vk[] = {VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_PRIOR, VK_NEXT, VK_HOME, VK_END};
    return rng.chance(20) ? Space(rng.chance(10)) : Nav(vk[rng.below(8)], rng.chance(5));
  }
  Ev printable() { return C(static_cast<char>(33 + rng.below(94))); }
  Ev punctuation() { return C(from(",.<>?!;:'\"[]{}\\|/-_=+~@#$%^&*()`,.<>")); }
  Ev numberPad() {
    static const unsigned vk[] = {96, 97, 98, 99, 100, 101, 102, 103, 104, 105, VK_DECIMAL, VK_ADD, VK_SUBTRACT, VK_MULTIPLY, VK_DIVIDE};
    return K(vk[rng.below(15)], 0, rng.chance(5));
  }
  Ev ctrlPunctuation() {
    static const unsigned vk[] = {VK_OEM_COMMA, VK_OEM_PERIOD, '1', VK_OEM_2, VK_OEM_1, VK_OEM_7};
    const unsigned v = vk[rng.below(6)];
    return K(v, v == '1' ? '1' : 0, v == '1', true);
  }
  Ev click() {
    const int n = static_cast<int>(s.ui.state.candidates.size());
    if (rng.chance(78)) return Click(static_cast<int>(rng.below(std::max(1, n))));
    const int odd[] = {-1, n, n + 1, n + 3, 100000, -100000, 1, 2};
    return Click(odd[rng.below(8)]);
  }
  Ev setting() {
    if (rng.chance(12)) return Simple(Ev::kToggle);
    if (rng.chance(8)) return Simple(Ev::kApplyAll);
    const int which = rng.chance(25) ? sLayout : static_cast<int>(rng.below(sCount));
    return Set(which, randomValue(rng, which));
  }

  Ev listOp() {
    const size_t w = rng.below(1000);
    if (s.ui.state.selectionStyle == IPC::CandidateSelectionStyle::kShiftDigits && w >= 220 && w < 330) {
      if (rng.chance(60)) push(Nav(VK_NEXT));
      return C(from("!@#$%^&*("));
    }
    if (w < 220) return navigation();
    if (w < 260) return C(static_cast<char>('1' + rng.below(9)));
    if (w < 300) return C(from("asdfghjklzxcvbASDFJK"));
    if (w < 345) return rng.chance(50) ? C(from("!@#$%^&*(")) : K(0, '1' + rng.below(9), true);
    if (w < 440) return Enter();
    if (w < 520) return Enter(true);
    if (w < 545) return Tab(rng.chance(30));
    if (w < 635) return rng.chance(60) ? Esc() : Bksp();
    if (w < 730) return C(from("+=-_"));
    if (w < 785) return C('?');
    if (w < 815) return C('`');
    if (w < 850) return C(from("jkhlJKHL"));
    if (w < 875) return punctuation();
    if (w < 955) return click();
    if (w < 965) return rng.chance(50) ? Enter(false, true) : CtrlBackslash();
    if (w < 972) return rng.chance(50) ? ctrlPunctuation() : numberPad();
    if (w < 975) return Del();
    if (w < 985) return printable();
    return rng.chance(50) ? Simple(Ev::kReset) : setting();
  }
  Ev listOpOrReset() {
    return rng.chance(3) ? Simple(Ev::kReset) : listOp();
  }

  // Big5, number and transliteration input, recognised by what they show.
  bool inputMode() {
    const std::string& buf = s.ui.state.composingBuffer;
    const char* set = nullptr;
    if (starts(buf, "[Big5")) set = "0123456789abcdefABCDEFa4a4a4cdef4040gz";
    else if (starts(buf, "[數字]")) set = "0123456789012345678901234567890123456789..-aQ";
    else if (starts(buf, "[文字")) set = "aiueokakikukekosashitetonnamuyarawagzbpdhang-'AKI1";
    else return false;
    const bool shown = !s.ui.state.candidates.empty();
    const size_t w = rng.below(100);
    if (w < 48) { repeat(C(from(set)), 1); if (rng.chance(30)) push(C(from(set))); }
    else if (w < 62 && shown) push(listOp());
    else if (w < 70 && shown) { if (rng.chance(60)) push(Nav(VK_NEXT)); push(C(from("!@#$%^&*("))); }
    else if (w < 73) push(click());
    else if (w < 80) push(Bksp());
    else if (w < 84) push(Enter(rng.chance(10), rng.chance(10)));
    else if (w < 86) push(Esc());
    else if (w < 87) push(Space(rng.chance(30)));
    else if (w < 89) push(Simple(Ev::kReset));
    else if (w < 91) push(setting());
    else if (w < 94) push(navigation());
    else if (w < 95) push(numberPad());
    else if (w < 96) push(CtrlBackslash());
    else push(C(from(set)));
    return true;
  }

  void featureMenu() {
    if (rng.chance(30)) sentence();
    if (rng.chance(75)) push(CtrlBackslash());
    else { push(C('`')); push(C('`')); }
    const size_t which = rng.below(4);
    const size_t how = rng.below(100);
    if (how < 40) push(C(static_cast<char>('1' + which)));
    else if (how < 60) push(Click(static_cast<int>(which)));
    else if (how < 80) { repeat(Nav(rng.chance(50) ? VK_RIGHT : VK_DOWN), which); push(Enter()); }
    else if (how < 85) push(Esc());
  }

  void episode() {
    const size_t w = rng.below(1000);
    if (w < 150) sentence();
    else if (w < 250) {  // candidates
      sentence();
      if (rng.chance(40)) repeat(Nav(VK_LEFT), rng.below(4));
      if (rng.chance(10)) repeat(Nav(VK_HOME), 1);
      push(rng.chance(50) ? Space() : Nav(VK_DOWN));
    } else if (w < 310) {  // the punctuation list
      if (rng.chance(60)) sentence();
      if (rng.chance(30)) push(Nav(VK_LEFT));
      push(C('`'));
      if (rng.chance(35)) push(C(from(",.?!'\"[]<>;:`a1`")));
      else if (rng.chance(20)) push(click());
    } else if (w < 380) featureMenu();
    else if (w < 460) {  // marking
      sentence();
      if (rng.chance(40)) sentence();
      const size_t how = rng.below(4);
      if (how == 0) push(Nav(VK_HOME, true));
      else if (how == 1) { push(Nav(VK_HOME)); repeat(Nav(VK_RIGHT, true), 1 + rng.below(5)); }
      else repeat(Nav(VK_LEFT, true), rng.chance(70) ? 1 + rng.below(4) : 5 + rng.below(8));
      const size_t then = rng.below(100);
      if (then < 50) push(Enter());
      else if (then < 75) { push(C('?')); if (rng.chance(60)) push(rng.chance(50) ? Enter() : click()); }
      else if (then < 85) push(rng.chance(50) ? Esc() : Nav(VK_RIGHT));
      else if (then < 90) push(Simple(Ev::kReset));
    } else if (w < 525) {  // associated phrases
      sentence();
      repeat(Nav(VK_LEFT), rng.below(3));
      push(Enter(true));
    } else if (w < 575) {  // output forms
      if (rng.chance(50)) push(Set(sCtrlEnter, static_cast<int>(rng.below(6))));
      sentence();
      if (rng.chance(50)) push(Nav(VK_LEFT));
      if (rng.chance(30)) push(rng.chance(50) ? C(',') : C('A'));
      push(Enter(false, true));
    } else if (w < 660) {  // punctuation, sometimes repeated
      if (rng.chance(50)) sentence();
      const Ev p = rng.chance(20) ? ctrlPunctuation() : punctuation();
      repeat(p, rng.chance(50) ? 1 : 2 + rng.below(3));
    } else if (w < 690) {
      if (rng.chance(70)) sentence();
      repeat(numberPad(), 1 + rng.below(3));
    } else if (w < 705) {  // a setting or layout changes over an unfinished reading
      auto& map = strokes[s.cfg.layout];
      auto it = map.find(rng.pick(rng.pick(favourite)));
      if (rng.chance(40)) sentence();
      if (it != map.end() && it->second.size() > 1)
        for (size_t i = 0, n = 1 + rng.below(it->second.size() - 1); i < n; ++i) push(it->second[i] == ' ' ? Space() : C(it->second[i]));
      const size_t then = rng.below(100);
      if (then < 25) push(Space(true));
      else if (then < 35) { push(Set(sSpaceChooses, 0)); push(K(VK_SPACE, 32, false, true)); }
      else push(then < 80 ? Set(sLayout, static_cast<int>(rng.below(6))) : setting());
    } else if (w < 750) {
      static const unsigned vk[] = {VK_LEFT, VK_RIGHT, VK_HOME, VK_END};
      repeat(Nav(vk[rng.below(4)]), 1 + rng.below(3));
    } else if (w < 785) {
      const size_t k = rng.below(5);
      push(k == 0 ? Bksp() : k == 1 ? Del() : k == 2 ? Tab(rng.chance(40)) : k == 3 ? Esc() : Bksp());
    } else if (w < 815) {
      push(k_shift_space_or_letter());
    } else if (w < 850) push(Enter(rng.chance(15), rng.chance(10)));
    else if (w < 880) push(Simple(Ev::kReset));
    else if (w < 930) push(setting());
    else if (w < 936) push(Simple(Ev::kRefresh));
    else if (w < 942) push(Simple(Ev::kRestart));
    else if (w < 952) {
      // A user phrase file edited by hand: odd values for readings being typed.
      auto& words = rng.pick(favourite);
      const size_t at = rng.below(words.size()), n = 1 + rng.below(4);
      std::string key;
      for (size_t j = at; j < words.size() && j < at + n; ++j) key += (j > at ? "-" : "") + words[j];
      static const char* odd[] = {"HelloWorldAgain", "\xF0\x9F\x98\x80", "a", "\xE9\x95\xB7\xE9\x95\xB7\xE9\x95\xB7\xE9\x95\xB7\xE9\x95\xB7\xE9\x95\xB7\xE9\x95\xB7\xE9\x95\xB7\xE9\x95\xB7"};
      Ev e = Simple(Ev::kOddPhrase);
      e.s = std::string(odd[rng.below(4)]) + " " + key;
      push(e);
      type(words);
    } else if (w < 970) push(click());
    else if (w < 990) push(printable());
    else push(K(rng.below(250), rng.below(128), rng.chance(50), rng.chance(30)));
  }
  Ev k_shift_space_or_letter() {
    return rng.chance(50) ? Space(rng.chance(60)) : C(static_cast<char>((rng.chance(60) ? 'A' : 'a') + rng.below(26)));
  }

  Ev next() {
    if (q.empty()) {
      if (inputMode()) {
      } else if (!s.ui.state.candidates.empty() && rng.chance(88)) {
        push(listOpOrReset());
      } else {
        episode();
      }
    }
    if (q.empty()) push(printable());
    Ev e = q.front();
    q.pop_front();
    return e;
  }
};

// ---------------------------------------------------------------- setup
struct World {
  std::string dir;
  std::filesystem::path temp, userDirectory;
  std::shared_ptr<harness::Language> language;
  explicit World(const std::string& d) : dir(d) {
    temp = std::filesystem::temp_directory_path() / ("mcb_session_" + std::to_string(getpid()));
    std::filesystem::create_directories(temp);
    userDirectory = temp / harness::kUserDirectoryName;
    language = harness::openLanguage(dir, userDirectory);
    if (!language) exit(3);
  }
  ~World() { std::error_code ec; std::filesystem::remove_all(temp, ec); }
  void start(Session& s, const std::string& name, bool services) {
    writeFile(userDirectory / "user.txt", "");
    writeFile(userDirectory / "exclude.txt", "");
    s.userDirectory = userDirectory;
    s.env.language = language;
    s.offerReplacements(false);
    s.dataDir = dir;
    s.env.ui = &s.ui;
    s.env.dictionaryJson = services ? dir + "/dictionary_service.json" : "";
    s.env.usagePath = temp / name;
    std::filesystem::remove(s.env.usagePath);
    s.start();
  }
};

#include "scenarios.h"

int main(int argc, char** argv) {
  setenv("TZ", "UTC", 1);
  if (argc == 3 && std::string(argv[1]) == "scenarios") return scenarios(argv[2]);
  if (argc != 8 || std::string(argv[1]) != "random") {
    fprintf(stderr, "usage: driver random data strokes first seeds events marks | driver scenarios data\n");
    return 2;
  }
  const std::string dir = argv[2];
  const int first = atoi(argv[4]), seeds = atoi(argv[5]), events = atoi(argv[6]);
  Data data((dir + "/data.txt").c_str());
  std::vector<std::vector<std::string>> pool;
  std::set<std::string> wanted;
  buildPool(data, pool, wanted);
  std::map<int, std::map<std::string, std::string>> strokes;
  {
    std::ifstream in(argv[3]);
    std::string line;
    while (std::getline(in, line)) {
      const auto t1 = line.find('\t'), t2 = line.find('\t', t1 + 1);
      strokes[std::stoi(line.substr(0, t1))][line.substr(t1 + 1, t2 - t1 - 1)] = line.substr(t2 + 1);
    }
    if (strokes.size() != 6) { fprintf(stderr, "bad stroke file\n"); return 2; }
  }
  FILE* marks = fopen(argv[7], "w");
  World world(dir);
  for (int seed = first; seed < first + seeds; ++seed) {
    g_now = 1700000000.0 + seed * 1000;
    Session s;
    world.start(s, "usage" + std::to_string(seed), seed % 8 != 3);
    Rng pick(seed * 1000 + 3);
    std::vector<std::vector<std::string>> favourite;
    for (int i = 0; i < 6; ++i) favourite.push_back(pick.pick(pool));
    Generator g{Rng(seed * 7919 + 11), s, favourite, strokes, {}};
    for (int i = 0; i < sCount; ++i) s.cfg.*kField[i] = randomValue(g.rng, i);
    s.cfg.layout = seed % 6;
    if (seed % 5 == 0) s.cfg.associated = 1;
    s.applyAll();
    for (int n = 0; n < events; ++n) {
      g_now += g.rng.chance(70) ? 0 : g.rng.chance(95) ? 1 + g.rng.below(600) : 5400 * (1 + g.rng.below(30));
      const Ev e = g.next();
      Before b;
      b.state = harness::probeState(*s.c);
      b.buf = s.ui.state.composingBuffer;
      b.tip = s.ui.state.tooltip;
      b.candidates = s.ui.state.candidates;
      b.index = s.c->candidateIndex();
      b.forced = s.ui.state.forceVertical;
      b.vertical = s.ui.state.candidateWindowVertical;
      s.run(e);
      printf("%d %d %s\n%s", seed, n, describe(e).c_str(), s.record().c_str());
      if (g_marks) {
        fprintf(marks, "%d %d %u\n", seed, n, g_marks);
        for (int f = 1; f <= 11; ++f)
          if (g_marks & (1u << f)) hit("fix-path:F" + std::to_string(f));
      }
      cover(s, e, b, "seed " + std::to_string(seed) + " event " + std::to_string(n));
      hit("events");
    }
  }
  fclose(marks);
  for (const char* state : kStates) { g_count["state:" + std::string(state)]; g_count["reset@" + std::string(state)]; }
  for (const char* name : kRequired) g_count[name];
  for (auto& [name, n] : g_count) fprintf(stderr, "count %s %zu\n", name.c_str(), n);
  for (auto& [name, where] : g_first) fprintf(stderr, "first %s %s\n", name.c_str(), where.c_str());
  return 0;
}
