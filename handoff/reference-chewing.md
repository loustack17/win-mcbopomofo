# Ideas from windows-chewing-tsf

`https://codeberg.org/chewing/windows-chewing-tsf` is a Chewing input method for Windows, written in Rust. The maintainer suggested it as a reference. From a cloud session Codeberg blocks the address; `https://github.com/chewing/windows-chewing-tsf` holds the same project.

It is GPL-3.0-or-later and this project is MIT: take ideas, never code. Do not give its sources to an agent that writes code here.

Read at `2350b1b` (2026-12-28), compared with `rust` here:

| Topic | There | Here | Use it in |
|---|---|---|---|
| Pipe name | One name per user, made from the user's SID | One fixed name for everybody on the machine | Pipe migration |
| Pipe access | The user, the system, administrators and app containers | Everyone | Pipe migration |
| Checking the server | The client checks the signature of the server's program | No check. Our builds are not signed, so at most the path or the user of the process can be checked | Pipe migration, to be decided |
| `%APPDATA%` in packaged (MSIX) hosts | Moved its data directory, because Windows shows such a host a private copy | `LangBarButton.cpp` reads and writes `mcbopomofo.ini` from inside the host program, so a setting changed there may not reach the server | Settings and client migration: let the server write the settings |
| Floating point state | Sets a known state on entry and restores the host's, after crashes in Delphi programs | Not handled | Client migration |
| Text stores that read the buffer of an empty text | Always passes a pointer to an empty text | `StateEditSession.cpp` passes `NULL` to `InsertTextAtSelection` with `TF_IAS_QUERYONLY` | Client migration |
| Windows interfaces | The `windows` crate, with COM objects made by `#[implement]` | Not used yet | From the first part that needs COM |

What is listed under "Here" was read in the code. That it causes trouble in real programs is not proven.
