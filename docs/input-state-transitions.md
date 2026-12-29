# Input State Transitions

## 1. Purpose

This document describes the states of the input session (`State` in
`rust/src/state.rs`) and the main paths between them. It is implementation
oriented and does not attempt to cover every key branch.

## 2. States

| State | Shows composed text | Description |
| --- | --- | --- |
| `Empty` | no | Nothing is composed or shown. |
| `Inputting` | yes | Composing. |
| `Marking` | yes | A range of readings is marked. |
| `Big5` | no | Big5 code input. |
| `Listing` | depends | A list is shown, with a highlighted item. |

The lists of `Listing`:

| List | Shows composed text |
| --- | --- |
| Words (candidates or punctuation) | yes |
| Associated phrases | yes |
| Dictionary services | yes |
| Boost or exclude menu | yes |
| Follow-ups (Plain Bopomofo), feature menu, dates | no |
| Number input, transliteration | no; they show their own typed text |

Committing and discarding are not states. They are effects of a transition: a
focus loss, or opening the feature menu, commits the composed text that the state
shows, while cancelling discards it.

## 3. Primary Transition Paths

```mermaid
stateDiagram-v2
    [*] --> Empty

    Empty --> Inputting : Bopomofo
    Empty --> Features : Ctrl+backslash
    Empty --> Words : backtick

    Inputting --> Words : Space / Down / backtick
    Inputting --> Marking : Shift+Left/Right
    Inputting --> Associated : typing / Shift+Enter
    Inputting --> Empty : Enter

    Marking --> Inputting : Enter / Esc
    Marking --> Services : ?

    Words --> Inputting : select / cancel
    Words --> Associated : Shift+Enter
    Words --> Services : ?
    Words --> PhraseMenu : + / -
    Words --> Empty : commit (Plain Bopomofo)
    Words --> Features : second backtick

    Associated --> Inputting : select / cancel
    Services --> Words : select / cancel
    PhraseMenu --> Words : cancel
    PhraseMenu --> Inputting : confirm

    Features --> Big5
    Features --> Dates
    Features --> Number
    Features --> Transliteration

    Big5 --> Empty : commit / cancel
    Dates --> Empty : commit / cancel
    Number --> Empty : commit / cancel
    Transliteration --> Empty : commit / cancel
```

## 4. Lists

A newly opened list highlights its first item. Services, associated phrases and
the phrase menu keep the state below them, so Esc, Backspace or Cancel returns to
it with the item that was highlighted.

## 5. Keys That Enter Special States

| Key / action | From | To | Notes |
| --- | --- | --- | --- |
| `Ctrl+\` | composing, Big5, associated phrases, follow-ups | feature menu | Commits the composed text first. |
| `Space` / `Down` | composing, no unfinished reading | candidates | Space only when it is set to choose candidates. |
| `` ` `` | no unfinished reading | punctuation list | Needs punctuation data. |
| `` ` `` | punctuation list | feature menu | Removes what the list inserted, then acts as `Ctrl+\`. |
| `?` | candidates or marking | dictionary services | Candidates only in McBopomofo mode. |
| `+` / `=` | candidates | boost menu | Multi-syllable words only, McBopomofo mode. |
| `-` / `_` | candidates | exclude menu | Multi-syllable words only, McBopomofo mode. |
| `Shift+Enter` | composing or candidates | associated phrases | McBopomofo mode. |
| `Tab` | associated phrase hint | associated phrase list | |

## 6. Documentation Maintenance Principles

A new state or list changes this document, `Session::view()`
(`rust/src/session/view.rs`) and, when the Client must treat it differently,
`server-client-state-mapping.md`.
