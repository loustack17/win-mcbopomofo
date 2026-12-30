# Brief: fix what the real typing tests found

Worktree: (your worktree of `fix/typing-in-windows`), branch `fix/typing-in-windows` (from origin/rust; already has the pipe fix and tests/typing). Never push to `rust` or `master`, never merge, never force-push, never open a PR. You may push this branch. No AI attribution in commits. English commit messages.

Clean code and SOLID: small functions, intent-revealing names, few comments (only why, not what), no duplication. Smallest complete change. Read AGENTS.md first.

## 1. A reset from another program must not touch this program's text
The server has one composing state for all programs. A late RESET from the program that lost the focus clears what the new program is typing and returns that text to the wrong program.

- Add a client id (uint64) to KeyEventPayload, SelectCandidatePayload and RESET. One id per text service instance: process id and thread id combined. Give it to the TIP once, in one place. Messages without an id (DLLs of the previous version stay loaded in running programs until those restart) stay valid and mean id 0.
- Put the rule in a small class of its own in the Server, testable without Windows UI, not in the lambda in main.cpp. It knows which client is composing.
  - Key or selection from the client that is composing: as now.
  - Key from another client while text is composed: finish the old text as a reset does, keep that commit text for the old client, then handle the key from an empty state. The new client must not receive the old text.
  - RESET from the composing client: as now.
  - RESET from any other client: leave the composing state alone; reply with an empty composing state and the text kept for that client, if any, once. The reply must not carry another client's composing text, candidates or tooltip, and the popup must not change.
  - Kept texts must not grow without limit.
- Unit tests for every rule, plus Ipc round trip and messages without an id.
- Update the scenario `another program resets mid-syllable` to send a different client id. Add one: a second client sends a key while the first is composing.

## 2. A reset reply belongs to the context that holds the composition
`resetServerState_` applies the reply to the focused context, so a punctuation list leaves "你　" and number input leaves "[數字] 12" behind. Apply it to the context that owns `pComposition_` (range -> context). Without a composition there is nothing to write. Check that lastState_ and the composition are cleared as well.

## 3. A key the server declines must still produce its character
OnTestKeyDown claims it, the server declines it, and it vanishes (number pad and half-width punctuation with nothing composed).
- Number pad keys with nothing composed or listed: do not claim them, so the program gets the real key. First check in rust/src/session and the settings that the server never handles them in that state; if it can, do not do this and say so.
- Other printable ASCII digits and punctuation: the existing NativeAscii path commits the character, but only for LINE and WezTerm. Make it apply to every host and remove the host list. Update NativeAsciiPolicyTest.

## Verify
- Rust, C++ and pipe tests: `handoff/check.sh`.
- Windows: push the branch. fork-ci.yml runs only for master pushes and PRs, so for a run use a temporary branch `ci/typing-check` whose only difference is a workflow trigger, as ci/typing-probe did.
- Goal: all typing scenarios pass on three fresh machines, with fast typing repeated at least 200 times. Never weaken or skip a scenario to get green; if an expectation looks wrong, report it.

Bump nothing; the version is already alpha.12. Extend its CHANGELOG entry with one plain sentence per user-visible fix.

Finish with: what changed per point, run ids and numbers, anything not done or not certain.
