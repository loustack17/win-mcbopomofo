# Handover: win-mcbopomofo, Rust migration

State on 2026-12-30. Check GitHub first; it may have moved on.

This branch, `handoff/claude-code`, holds `CLAUDE.md`, `.claude/` and `handoff/`. The other files on it are an old copy of `rust`; read and change the code on `rust` or `master`. Never merge those three into `rust` or `master`. Do the work on the branch it belongs to and keep this branch as the source of rules and tools (`git worktree add ../work <branch>`, then run `REPO=../work handoff/check.sh ...`).

## Goal

The maintainer (GitHub `loustack17`) uses this input method every day. All maintained C and C++ is to become native Rust, one part at a time, keeping the way 小麥注音 behaves.

## Maintainer's rules

- Reply in Traditional Chinese (Taiwan), short, result first, plain words. Say what is proven and what is only assumed.
- Rust work goes to `rust`. Never merge `rust` into `master`. No GitHub release from `rust`; only CI artifacts `2.0.0-alpha.N`. PR #5 stays closed.
- New branch, then a pull request into `rust` or `master`. No direct pushes, no force pushes. Ask before merging.
- Review by Codex only: comment `@codex review`. cubic is no longer used.
- Not a translation: simplify, remove duplicate work, follow SOLID, clean code and Rust practice. Few comments, names that show intent, small functions. Older bugs in the part being worked on are fixed in the same pull request.
- Each part: implement, simplify pass, review, comparison of old and new, real typing on Windows, pull request.
- Roles: planning and review by Opus; implementation and tests by Sonnet subagents, with a separate agent for tests.
- Test only in the cloud or on GitHub runners, never on the maintainer's computer.
- Never delete the repository. Keep the number of branches low. Delete a branch once it is merged and no longer needed. A cloud session cannot delete remote branches (403), so name them to the maintainer after each merge.
- No AI attribution in commits or pull requests: no co-author trailer, session link or "Generated with" line. `.claude/settings.json` on this branch turns them off. Comment on GitHub only when needed.

## Done

- Input engine, key handling and input states are Rust (PRs up to #14, all in `rust`).
- Typing in windows: keys lost while other programs used the input method, text cleared or moved when switching programs, `[數字] 12` or a space left behind, number pad and half-width punctuation without output. In `rust` with PR #16 (2.0.0-alpha.12, CI artifact) and in `master` with PRs #15 and #17. The original brief is `handoff/typing-brief.md`.
- The C interface that only C++ tests used is gone and the engine tests are Rust (PR #19, 2.0.0-alpha.13). `BugReproTest` keeps what checks `InputController`, the key bridge and the C++ loading wrappers. Codex had reached its usage limit, so an Opus agent that had not worked on the change reviewed it, as the maintainer decided for that pull request.
- The CI is faster on both branches (PR #20 and #21): about 7.5 minutes on `rust` and 6.5 on `master`, from 10 to 15. A merge into `rust` is no longer built again: take the test installer from the run of the pull request, or start `fork-ci.yml` by hand on `rust`. Most of the remaining time is the MSI, which builds three architectures one after another.
- The log, the loading of dictionaries and the user's phrase files are Rust (PR #22, 2.0.0-alpha.14).
- The settings file is Rust (PR #24, 2.0.0-alpha.15).
- The language bar asks the server to switch settings (PR #25, 2.0.0-alpha.16). `CMD_GET_SETTINGS` keeps its format, because DLLs of the previous version reject additional fields.
- 1.0.0-beta.11 was released from `master` on 2026-12-30 (`fa027e5`). 1.0.0-beta.12 (`1dd1da6`, with PR #18 and #23) followed the same day. The next change to `master` that alters binaries needs beta.13.
- `tests/typing` types into real windows of the installed MSI, 102 scenarios on `master` and 105 on `rust`, run by `fork-ci.yml` on both branches. Both passed all of them on three fresh machines.

Why the label stayed behind: an editor that loses the focus ends the composition itself, before our reset runs, and keeps what it shows. `McBopomofoTIP::OnCompositionTerminated` now asks the server at that moment what should remain and replaces the shown text.

`rust` and `master` differ on purpose:

- `CompositionOwner` is Rust on `rust` and C++ on `master`, as each branch's `AGENTS.md` asks.
- `master` has the old C++ engine. Of the older engine bugs fixed on `rust` (F1 to F10 in `handoff/tools/compare/fix.py`), it has F3, F4, F7 and the boost and exclude menu part of F1. The rest was not ported, and not checked on `master`.

## Next

In progress on `feature/rust-pipe` (2.0.0-alpha.17): the server half of the communication (pipe server, decoding of requests, encoding of replies) in Rust, with the same format and behaviour. The client half stays C++ until the DLL is migrated, so that no Rust gets into the host programs yet. After it, in a pull request of its own because it changes the DLL: a pipe per user, access limited to that user, and a limit on the time a client waits for a reply.

`master` has PR #23, which fixes user names that are not ASCII. When `master` is merged into `rust`, keep the Rust side of the files that are gone there.

Then the pipe and the messages, the windows and the tray, ConfigApp, and the Client (TSF DLL) last. See `docs/maintenance-direction.md` on `rust`.

To be decided by the maintainer: nothing loads `data-plain-bpmf.txt`, so plain Bopomofo uses the ordinary dictionary.

C++ left on `rust` without tests, in lines: Server 5,600, Common 1,000, ConfigApp 3,000 (1,700 of them `resource.h`), Client 4,700. The input engine is done.

## Real typing on three Windows machines

`handoff/ci/` holds the files of the CI-only branch. On a branch `ci/typing-check` made from the work branch: put `typing-check.yml` in `.github/workflows/` and `repeat-typing.ps1` in `.github/`, apply `typing-diagnostics.patch`, commit and push. Never put them in a pull request. For `master`, remove the "Install Rust toolchain" step.

A run takes about 15 minutes. Each repeated round stops after 60 seconds and the job after 30 minutes. Put a limit on every wait: one stalled run cost an hour because the wait had none.

## Reference

`handoff/reference-chewing.md` lists what to take over from windows-chewing-tsf, a Rust input method, when the pipe, the settings and the client are migrated. Ideas only: its licence is GPL.

## A user name that is not ASCII

`handoff/ci/path-probe.yml` and `handoff/ci/probe/` run an installer on Windows with the code page of a Chinese system and a user directory named `王小明`. On a branch `ci/path-probe`, put the first in `.github/workflows/` and the second in `.github/`; `probe/source.txt` holds a release tag or the id of a CI run whose installer is to be tried. The same script shows how Windows reads odd settings files.

## Limits

- Tests cover x64 only, with simulated keys in plain editors and Notepad. LINE, browsers and Word have not been tried.

Do not start unasked: the Enshrouded problem (never inspect PUBG), wrong word choices, automated Chinese release notes.

## Known, left alone

- Nothing in the programs calls `src/Server/Engine/UTF8Helper` any more; only its own test, `EngineTest`, does.
- 32-bit programs on 64-bit Windows cannot use the input method. The maintainer decided not to support them.
- If the server restarts in the middle of a composition, text that is not committed yet can be cleared when the focus changes.
- Anyone on the machine may open the pipe, and a client has no read timeout, so a hung server blocks the program that is typing.
- `tests/test_cocreate.cpp`, `tests/RegisterCategories.cpp` and `scripts/enable_tip.ps1` use an old class id and nothing runs them.

## Checks on Linux

`handoff/setup.sh` once (as root; installs packages and builds the old engine into `~/mcb-tools`), then:

| Command | Expected |
|---|---|
| `handoff/check.sh rust` | clippy clean, 317 tests |
| `handoff/check.sh cpp` | 45 + 6 tests |
| `handoff/check.sh pipe` | 9 tests, under Wine |
| `cd handoff/tools/compare && SEEDS=200 EVENTS=500 ./run.sh fixes; ./run.sh all` | old and new engine give the same result |

`run.sh all` ends with `exit=1`. With `SEEDS=200` the counter `reset@AssocOverChoosing` is never reached, and there are a few sequences around number pad symbols such as `c3`, where the new engine deliberately differs: they can no longer be looked up, boosted or excluded as words. Any other difference is a bug. Run `fixes` before `all`.

- The pinned Rust 1.100.0 could not be downloaded in the old environment, so the scripts use `stable`. CI has a newer clippy: avoid `for i in a..b { x[i] }` and `assert!(x.is_empty())` on slices.
- `check.sh rust` and `cpp` need the `rust` branch. The C++ engine tests of `master` run in CI only.
- Windows builds, the MSI and real typing only run on GitHub Actions. `fork-ci.yml` runs for pull requests.
- A cloud session cannot edit a GitHub release (403). Publish with `fork-ci.yml` on `master` and `publish_release=true`, only when the maintainer asks; the maintainer then pastes the Chinese release notes.
- The proxy adds a "Generated by Claude Code" footer to pull requests and comments; it cannot be removed from the session.
- `gh pr` and `gh issue` do not work through the proxy; use `gh api repos/loustack17/win-mcbopomofo/...`.

## Branches to delete

Merged: `feature/language-bar-settings`, `ci/faster-build`, `ci/faster-build-master`, `feature/rust-dictionary-loading`, `feature/rust-settings`, `fix/dictionary-line-endings`, `fix/typing-in-windows-master`, `fix/unicode-user-directory`, `refactor/remove-test-ffi`, `refactor/simplify-engine`.

Not merged, but replaced or saved here: `ci/typing-check`, `ci/typing-check-master`, `ci/path-probe`, `fix/lost-keys`, and `ci/typing-probe`, whose tracing only served the diagnosis.
