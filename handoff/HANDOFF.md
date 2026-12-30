# Handover: win-mcbopomofo, Rust migration

State on 2026-12-30. Check GitHub first; it may have moved on.

This branch, `handoff/claude-code`, is `fix/typing-in-windows` plus `CLAUDE.md`, `.claude/` and `handoff/`. Never merge those three into `rust` or `master`. Do the work on the branch it belongs to and keep this branch as the source of rules and tools (`git worktree add ../work <branch>`, then run `REPO=../work handoff/check.sh ...`).

## Goal

The maintainer (GitHub `loustack17`) uses this input method every day. All maintained C and C++ is to become native Rust, one part at a time, keeping the way 小麥注音 behaves.

## Maintainer's rules

- Reply in Traditional Chinese (Taiwan), short, result first, plain words. Say what is proven and what is only assumed.
- Rust work goes to `rust`. Never merge `rust` into `master`. No GitHub release from `rust`; only CI artifacts `2.0.0-alpha.N`. PR #5 stays closed.
- New branch, then a pull request into `rust` or `master`. No direct pushes, no force pushes. Ask before merging.
- Always call both reviewers in one comment: `@codex review` and `@cubic-dev-ai review`. cubic's trial quota is used up and it does not review at the moment; say so when asking to merge.
- Not a translation: simplify, remove duplicate work, follow SOLID, clean code and Rust practice. Few comments, names that show intent, small functions. Older bugs in the part being worked on are fixed in the same pull request.
- Each part: implement, simplify pass, review, comparison of old and new, real typing on Windows, pull request.
- Roles: planning and review by Opus; implementation and tests by Sonnet subagents, with a separate agent for tests.
- Test only in the cloud or on GitHub runners, never on the maintainer's computer.
- Never delete the repository. Keep the number of branches low. Deleting remote branches is up to the maintainer.
- No AI attribution in commits or pull requests: no co-author trailer, session link or "Generated with" line. `.claude/settings.json` on this branch turns them off. Comment on GitHub only when needed.

## Done

- Input engine, key handling and input states are Rust (PRs up to #14, all in `rust`).
- PR #15 is in `master` (1.0.0-beta.11, not released): the server had no pipe instance between two requests, so keys were lost while other programs used the input method.

## In progress: `fix/typing-in-windows` (base `rust`, no pull request yet, 2.0.0-alpha.12)

Three commits: the pipe fix, the typing tests (`tests/typing`, run by `fork-ci.yml`), and the fixes for what those tests found. The design is in `handoff/typing-brief.md`.

Windows run 52682770971 on two of three fresh machines (the third was still running): 92 scenarios, 8 failed on each; repeated fast typing had no failure.

| Finding (all also in 1.0.0-beta.10) | State |
|---|---|
| A late reset from the program that lost the focus cleared what the next program was typing (你好 became 以好). Proven by server logs, run 52664064453. | Fixed: clients have an id, `CompositionOwner` decides |
| Number pad and half-width punctuation with nothing composed gave no character | Fixed |
| Leaving the punctuation list or number input by a focus change leaves "你　" or "[數字] 12" behind | **Not fixed**: 8 failures, 4 scenarios in EDIT and RICHEDIT50W |

The third one: the reset reply is now applied to the context of the composition instead of the focused one, but the text stays. Not yet known why. Check first whether `resetServerState_` runs before the host ends the composition (`OnCompositionTerminated` clears `pComposition_`), and whether the synchronous edit session is refused at that moment (`LogDiagnostic` "edit-request"). Do not weaken the scenarios.

Next steps:

1. Fix that, then a run with every scenario green on three machines. `ci/typing-check` is `fix/typing-in-windows` plus a workflow that runs on push; push there to start a run.
2. Simplify pass and an Opus review of the whole branch. Not done yet. Look closely at how `CompositionOwner` keeps text for a client that lost the composition, and at messages from DLLs of the previous version, which stay loaded until programs restart.
3. Pull request into `rust`, call both reviewers, ask before merging.
4. Suggested to the maintainer, not decided: port the same three fixes to `master` and release them together with beta.11.

## After that

- Port the C++ tests that use the test-only FFI to Rust, then remove that interface.
- Next migration part: Server settings and dictionary loading; then the rest of the Server, ConfigApp, and the Client (TSF DLL) last. See `docs/maintenance-direction.md`.

## Open questions for the maintainer

- cubic: upgrade, wait, or another reviewer?
- 32-bit programs on 64-bit Windows cannot use the input method: `installer.wxs` registers the x86 DLL only when `NOT VersionNT64`.
- The fix for dictionary files with CRLF line ends is only in `rust`; also in `master`?

Do not start unasked: the Enshrouded problem (never inspect PUBG), wrong word choices, automated Chinese release notes.

## Known, left alone

- Anyone on the machine may open the pipe, and a client has no read timeout, so a hung server blocks the program that is typing.
- `tests/test_cocreate.cpp`, `tests/RegisterCategories.cpp` and `scripts/enable_tip.ps1` use an old class id and nothing runs them.

## Checks on Linux

`handoff/setup.sh` once (as root; installs packages and builds the old engine into `~/mcb-tools`), then:

| Command | Expected |
|---|---|
| `handoff/check.sh rust` | clippy clean, 232 tests |
| `handoff/check.sh cpp` | 119 + 23 + 5 tests |
| `handoff/check.sh pipe` | 9 tests, under Wine |
| `cd handoff/tools/compare && SEEDS=200 EVENTS=500 ./run.sh fixes; ./run.sh all` | old and new engine give the same result |

`run.sh all` ends with `exit=1` because of a few sequences around number pad symbols such as `c3`, where the new engine deliberately differs: they can no longer be looked up, boosted or excluded as words. Any other difference is a bug. Run `fixes` before `all`.

- The pinned Rust 1.100.0 could not be downloaded in the old environment, so the scripts use `stable`. CI has a newer clippy: avoid `for i in a..b { x[i] }` and `assert!(x.is_empty())` on slices.
- Windows builds, the MSI and real typing only run on GitHub Actions. `fork-ci.yml` runs for pull requests.
- `gh pr` and `gh issue` do not work through the proxy; use `gh api repos/loustack17/win-mcbopomofo/...`.

## Branches to delete when the work is merged

`ci/typing-check`, `ci/typing-probe`, `fix/lost-keys`, `refactor/simplify-engine`, and this one.
