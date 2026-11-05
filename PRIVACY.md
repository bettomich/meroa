# MEROA privacy note

MEROA is local-first. It starts the Codex app-server that is already installed
on the Windows machine, requests the account usage/rate-limit data needed for
the tray view, and keeps that data in memory for the running process. During
connection setup it also asks Codex for the active authentication type. Account
details returned by Codex are not persisted or included in MEROA logs.

MEROA does not operate a MEROA cloud endpoint, send telemetry, retrieve
conversations or prompts, read Codex `auth.json` directly, access the
clipboard, or scan arbitrary user files. Provider executable discovery is limited
to known Codex installation locations and the standalone package cache. For the
Windows Store distribution it queries only the official `OpenAI.Codex` package's
installation metadata and checks fixed executable locations inside that package.

When the user selects Sign in with ChatGPT, MEROA asks the official local Codex
app-server to start its managed browser sign-in. MEROA opens only a validated
official HTTPS address returned by Codex. The address and pending login identifier
remain in memory only while that attempt runs; passwords and tokens are never
requested by MEROA. Codex owns the callback, credential storage and renewal, and
may update its own shared session. MEROA does not automatically replace another
authentication method or call account logout. Cancelling setup cancels the pending
login rather than signing out an existing account.

Language, setup completion and appearance choices are stored locally in the
application's WebView storage. The Windows startup preference uses the official
Tauri plugin; reading that preference does not enable startup. A fresh installation
does not enable startup implicitly.

The Codex child process is terminated when MEROA exits. No usage history is
persisted by the V1 application.

MEROA checks the public GitHub Releases endpoint for this repository once every
seven days while the app is running. This sends an ordinary HTTPS request to
GitHub, which receives the IP address and a MEROA version User-Agent; it sends
no Codex usage, conversations, credentials or device identifier. Failed checks
retry no sooner than the following day. Settings can disable automatic checks
or request a manual check. Check timestamps, that preference, and public release
metadata are stored locally in `update-check.v1.json` under the app data folder.

No installer is downloaded or executed by MEROA. Connection setup can open the
official Windows installation guide; installing Codex remains the user's action.
After confirmation in Settings,
the official installer download opens in the user's default browser. Downloading
and running the Windows setup remains the user's choice.
