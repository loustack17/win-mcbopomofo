# Changelog

## 2.0.0-alpha.16

Test build from the `rust` branch.

- The language bar now leaves the settings file to the background server, so its buttons and menu also work when the Windows user name has characters other than ASCII, and in Store apps that see their own copy of the settings folder.

## 2.0.0-alpha.15

Test build from the `rust` branch.

- The settings window no longer undoes what you switched from the language bar while it was open.
- Settings and the list of disabled programs now work when the Windows user name has characters other than ASCII, such as Chinese.
- Settings stay in effect while another program locks the settings file, instead of falling back to the defaults.

## 2.0.0-alpha.14

Test build from the `rust` branch.

- Boosting or excluding a phrase now works when the Windows user name has characters outside the system code page.
- A boosted or excluded phrase now takes effect at once, also when it was only moved from the other list.
- Your phrases stay loaded while another program locks their file.

## 2.0.0-alpha.13

Test build from the `rust` branch.

- Remove code that only tests used. Typing works as before.

## 2.0.0-alpha.12

Test build from the `rust` branch.

- Fix keys that were sometimes lost when typing quickly.
- Switching programs no longer clears what you are typing in the new one, or moves it into the old one.
- Leaving the punctuation list or number input no longer leaves a space or the `[數字]` label behind.
- Number pad keys and half-width punctuation are no longer lost when nothing is being composed.

## 2.0.0-alpha.11

Test build from the `rust` branch.

- Symbols typed from the number pad can no longer be looked up, boosted or excluded as if they were words.
- Simplify the input engine code.

## 2.0.0-alpha.10

Test build from the `rust` branch.

- Move key handling and candidate selection to Rust. The input engine is now all Rust; typing works as before, apart from the fixes below.
- A newly opened list starts at its first item. Going back to the previous list keeps the item that was highlighted.
- Shift+number now selects from the page that is shown, not always from the first page.
- Switching to another window during number input or transliteration no longer enters the label such as `[數字]`.
- Pressing the backtick twice now opens the feature menu without leaving the punctuation symbol behind.
- After adding or excluding a phrase from the candidate menu, the cursor returns to where it was.
- Pressing `?` on a marked phrase or a candidate with no dictionary installed now beeps, instead of showing an empty menu or doing nothing.
- Switching to another window while the punctuation list is open no longer enters the symbol it shows.
- Shift+Space with an unfinished reading now beeps, instead of entering the Bopomofo symbols.
- Typing no longer beeps when there is no associated phrase to suggest.
- Fix a typo in the Chinese text of the menu item that excludes a phrase.

## 2.0.0-alpha.9

Test build from the `rust` branch.

- Move composing, candidate selection and ordering, Tab cycling, associated phrases, marking, and the Ctrl+Enter output formats to Rust with unchanged typing results, apart from the fixes below.
- Choosing an associated phrase after only part of a longer word now enters it. It used to do nothing.
- The associated phrase 鬧嚷嚷 can now be entered. It used to do nothing.
- Choosing an associated phrase no longer changes the characters around it.
- Font annotation shows the plain characters when its data files are missing. The composed text used to disappear.

## 2.0.0-alpha.8

Test build from the `rust` branch.

- Move the Big5 code, number, and text transliteration input modes to Rust.
- A Big5 code that does not stand for exactly one character is now refused. Some invalid codes used to enter `?`, an empty character, or two characters.
- A long transliteration is no longer left out of the candidates.

## 2.0.0-alpha.7

Test build from the `rust` branch.

- Move the reading grid, the path walk, and the user override model to Rust with unchanged typing results.
- When an associated phrase cannot be applied, the words selected before stay on the screen.

## 2.0.0-alpha.6

Test build from the `rust` branch.

- Move Bopomofo composition (keyboard layouts and Hanyu Pinyin) to Rust with unchanged input behavior.
- Switching from the Hanyu Pinyin layout to a Bopomofo layout now takes effect without restarting the input method.
- Switching to or from Hanyu Pinyin discards the unfinished reading, and applying settings without changing the layout keeps it.

## 2.0.0-alpha.5

Test build from the `rust` branch.

- Restructure the Rust modules for readability with unchanged behavior.

## 2.0.0-alpha.4

Test build from the `rust` branch.

- Move the dictionary layer (phrase lookup, user phrases, exclusions, replacements, associated phrases, and Bopomofo annotation) to Rust with unchanged results.
- User phrase, exclusion, and replacement files can be edited and saved while the input method is running.
- A phrase replacement of a single ASCII character is no longer ignored when spaces or tabs follow it.
- Annotated characters no longer carry a stray carriage return.
- Fix Bopomofo annotation when the installation path has characters outside the system code page.

## 2.0.0-alpha.3

Test build from the `rust` branch.

- Redesign the migrated Rust modules around Rust idioms instead of the C++ structure, with unchanged input behavior.
- Remove the unused Braille-to-Bopomofo conversion.
- Read the clock only when a dictionary entry is a date or time macro.
- Skip hand-edited lines in `candidate-usage.txt` whose count is negative, too large, or preceded by spaces.

## 2.0.0-alpha.2

Test build from the `rust` branch.

- Move date, time, and zodiac input macros to Rust with unchanged output.
- Move Bopomofo Braille conversion to Rust with unchanged output, and port its tests.

## 2.0.0-alpha.1

Test build from the `rust` branch.

- Start the incremental Rust migration in the `rust/` crate, built for x64, x86, and ARM64 by CMake and CI.
- Move candidate usage counting to Rust with unchanged behavior and file format.
- Move Chinese, Roman, and Suzhou number conversion to Rust with unchanged output.

## 1.0.0-beta.10

- Sort candidates of the same length by how often they are explicitly selected, starting from the second selection. Counts persist in `candidate-usage.txt` under the user data directory.
- Add a setting to turn usage sorting off, which also stops recording. It is on by default.

## 1.0.0-beta.9

- Merge upstream `ce233d6`: updated phrase data (`data.txt`, `data-plain-bpmf.txt`, `associated-phrases-v2.txt`) and the number-row passthrough guard from `7f7ae3a`.
- Keep the fork's top-row digit commit behavior; adapt the upstream number-row regression to assert it.
- Keep a standalone Shift toggle when a key pressed before Shift is released while Shift is held.

## 1.0.0-beta.8

- Commit unassigned top-row digits directly in Chinese mode, including pending completed Chinese at the end of the composing buffer.
- Preserve phonetic digit mappings, candidate selection, unfinished readings, insertion within text, and existing number-pad behavior.
- Extend keyboard-layout regressions to cover top-row digits across all six supported layouts.

## 1.0.0-beta.7

- Preserve exact pure-space input in Braille encoding, decoding, and token conversion while retaining mixed-content normalization.
- Run the complete Braille test suite in root CTest and CI, and preserve its independent build.
- Consolidate Braille regressions into their owning test target and retain uppercase-indicator assertions.
- Remove unreferenced process-close tooling, machine-specific OpenCC probes, and obsolete compatibility headers.
- Consolidate development guidance and correct installer and test documentation.

## 1.0.0-beta.6

- Merge upstream commit `978b39d`, requiring a following cell before interpreting a Braille uppercase indicator.
- Add incomplete Unicode/ASCII indicator and complete letter round-trip regressions to the existing CI test target.
- Preserve the fork's input compatibility fixes, keyboard layout coverage, release workflow, and repository cleanup.

## 1.0.0-beta.5

- Route uppercase ASCII letters to configured English letter output before phonetic reading recognition, including Hanyu Pinyin.
- Cover all six supported keyboard layouts with 624 Shift-letter combinations and ordinary Chinese input checks.

## 1.0.0-beta.4

- Normalize Shift-modified uppercase ASCII letters at the Windows key bridge so the engine applies the configured letter case.
- Commit standalone uppercase letters through the input method instead of relying on the host to replay a declined key.
- Preserve Shift modifiers for candidate selection and Space, Enter, Tab, cursor, and Ctrl shortcuts.
- Add regression coverage for all 26 letters in both case settings, pending Chinese text, and modifier preservation.

## 1.0.0-beta.3

- Add a guarded TSF literal commit for unconsumed ASCII punctuation and digits in LINE and WezTerm when composition and candidates are empty.
- Register a Shift-release preserved key, retaining actual key-up handling and cancelling modified Shift presses.
- Shut down the server through its cleanup loop when the installer requests closure.
- Allow the installer to terminate a lingering legacy server after a five-second graceful-close attempt.
- Restore the server tray icon when Windows Explorer recreates the taskbar.

The missing tray icon and candidate windows in the reported installation were
restored by restarting its old server. Updated host key routing still requires
testing with the installed beta.3 build.

## 1.0.0-beta.2

- Commit punctuation immediately at the end of the normal composing buffer.
- Pass unchanged half-width ASCII punctuation through from an empty buffer.
- Route standalone Shift consistently through TSF test and actual callbacks.
- Pass Space to the host when no composition or candidates are active.
- Add opt-in local TSF diagnostics for host compatibility investigation.
- Generate binary, installer, and artifact version metadata from one source.

LINE and WezTerm compatibility requires installed-build testing. Host-specific
punctuation failures are still under investigation.

## 1.0.0-beta.1 (upstream baseline)

Upstream baseline `7b09eef`, designated as the first beta for this fork's version
history. No upstream release or tag is modified.
