# Changelog

## 1.0.0-beta.12

- Characters annotated for Bopomofo fonts no longer carry a stray line break character.
- The input method now works when the Windows user name has characters other than ASCII, such as Chinese. On a Chinese system the server stopped when it started; elsewhere it did not find the settings and the phrases of the user.

## 1.0.0-beta.11

- Fix keys that were sometimes lost when typing quickly.
- Switching programs no longer clears what you are typing in the new one, or moves it into the old one.
- Leaving the punctuation list or number input no longer leaves a space or the `[數字]` label behind.
- Number pad keys and half-width punctuation are no longer lost when nothing is being composed.
- Pressing `` ` `` twice no longer discards the text typed before it.
- The menu that boosts or excludes a phrase no longer starts on Cancel.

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
