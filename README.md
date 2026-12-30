<p align="center">
  <img src="assets/brand/meroa-app-icon.svg" width="96" alt="MEROA app icon">
</p>

<h1 align="center">MEROA</h1>

<p align="center">
  <strong>Know what you have.<br>Protect what you need.</strong>
</p>

<p align="center">
  A small Windows tray utility for checking your Codex usage without leaving your work.
</p>

<p align="center">
  <a href="https://github.com/bettomich/meroa/releases/download/v0.5.0/MEROA_0.5.0_x64-setup.exe"><strong>Download for Windows</strong></a>
  ·
  <a href="https://github.com/bettomich/meroa/releases/latest">Latest release</a>
</p>

<p align="center">
  <img src="docs/ui-phase-1/compact.png" width="320" alt="Compact view showing remaining Codex quotas">
  <img src="docs/ui-phase-1/expanded-green.png" width="320" alt="Expanded view with the dotted gauge and reset countdown">
</p>

## What is MEROA?

MEROA is a local-first, tray-first Windows utility for checking Codex usage.

It shows the information you need in one compact popover:

- 5 Hours
- Weekly
- Credits
- Reset time

No separate dashboard. No MEROA account. Open it from the system tray, check your limits, and continue working.

## See your limits at a glance

The compact view shows your remaining quotas as two arcs. Select **Expand** to see credits, reset time and the selectable dotted gauge. If Codex reports a single window, only that arc is shown.

Data refreshes automatically. You can also refresh it manually from the popover.

If fresh data is temporarily unavailable, MEROA keeps the last valid values visible and marks them as stale instead of replacing them with misleading information.

## Built for the tray

MEROA starts quietly in the Windows notification area.

The tray indicator can follow the currently limiting window automatically, or you can choose what it displays:

- Automatic
- 5 hours
- Weekly

<p align="center">
  <img src="docs/ui-phase-1/settings-light.png" width="320" alt="Settings in light mode">
</p>

Click the tray icon to open the popover. Click outside it to return to your work.

## Private by design

MEROA works locally with the Codex app-server installed on your computer.

No conversations.<br>
No prompts.<br>
No MEROA cloud storage.

MEROA also:

- does not require a MEROA account;
- does not send MEROA telemetry;
- does not read Codex `auth.json` directly;
- does not inspect your source code or documents.

Codex may still use its normal network connection when providing usage data. MEROA does not add another cloud service between you and Codex.

Read the full [privacy note](PRIVACY.md) and the [data-source documentation](docs/CODEX_USAGE_SOURCE.md).

## Download

### MEROA 0.5.0

[Download the Windows x64 installer](https://github.com/bettomich/meroa/releases/download/v0.5.0/MEROA_0.5.0_x64-setup.exe)

You can also view the [release notes](https://github.com/bettomich/meroa/releases/tag/v0.5.0), [build information](release/BUILD_INFO.md), and [SHA-256 checksum](release/SHA256SUMS.txt).

## Installation

1. Download `MEROA_0.5.0_x64-setup.exe` from the official release.
2. Open the installer.
3. Launch MEROA. A new installation opens the welcome guide automatically.
4. Continue to Connect ChatGPT. MEROA checks for an existing Codex session. If
   needed, choose Sign in with ChatGPT and complete the official browser flow.
5. Wait for MEROA to confirm that current usage is available, then confirm your
   language and optional Start with Windows preference.
6. Find the MEROA indicator in the Windows notification area and click it to
   open the popover.

Windows may initially place MEROA under the hidden icons arrow (`^`).

You can skip connection setup and reopen it from **Settings → Provider → Manage**.
If Codex is not found, the guide links to the official Windows installation
instructions and lets you check again. Some distributions may not expose a
compatible local Codex executable; MEROA does not install it automatically.

The installer supports Italian and English, with Windows language
detection and a language selector. The application remembers its own manual
language choice. **Start with Windows** is optional and is never enabled merely
by launching the application.

To update an existing installation, quit MEROA from its menu, then run the new
installer using the existing installation location. MEROA checks for new releases, but does not install them automatically.

## Appearance and motion

- Choose System, Light or Dark under Settings → Appearance.
- Active dots are black by default; Settings also offers white and green.
- At 10% remaining, active dots turn red regardless of the chosen color.
  Consumed dots retain their existing appearance.
- Reset shows only a large, centered countdown.
- The persistent Animations switch is ON by default. OFF cancels decorative
  animations immediately, while the countdown and usage refresh remain active.
- System reduced motion overrides ON.

## Update notifications

MEROA checks GitHub Releases once every seven days while MEROA is
running. Settings shows an update notice, a manual check button and an option to
disable automatic checks. Nothing is downloaded or installed without a choice:
after confirmation, the official installer download opens in the default browser.
See [weekly update checks](docs/UPDATE_CHECKS.md) for scheduling and privacy details.

## Windows SmartScreen

MEROA 0.5.0 is not code-signed yet. Windows SmartScreen may therefore show a warning when you open the installer.

Download only from the official release and compare the installer with [the published SHA-256 checksum](release/SHA256SUMS.txt). If it differs, do not run it.

## Requirements

- Windows 10 or Windows 11
- x64 system
- A compatible local Codex installation to read usage; sign-in can be completed
  through MEROA's guided browser flow

MEROA does not require an API key or a separate MEROA login.

## Roadmap

Available in 0.5.0:

- Compact and expanded views, light and dark themes, and guided setup

- Codex 5 Hours, Weekly, Credits, and Reset values
- automatic and manual refresh
- dynamic tray indicator
- Automatic, 5 hours, and Weekly tray modes
- stale-data handling
- English and Italian interface
- optional Windows autostart
- single-instance behaviour
- persistent active-dot color and motion preferences
- centered reset countdown and reduced-motion support
- weekly update checks, Settings notices and consent before opening downloads

Planned:

- Reserve
- Pace
- usage alerts
- local usage history

Reserve and Pace are planning tools. They will not modify or block the limits provided by Codex.

## Technical / Development

MEROA is built with:

- Tauri 2
- React
- TypeScript
- Rust

The Codex integration is isolated from the interface and communicates with the locally installed Codex app-server.

### Run locally

```powershell
npm install
npm run tauri:dev
```

### Verify the project

```powershell
npm test
npm run build
npm run tauri:build
```

See [Codex usage source](docs/CODEX_USAGE_SOURCE.md) for details about the data boundary and normalization.
See [onboarding and Windows verification](docs/ONBOARDING.md) for the new local
flow, limitations and manual acceptance checklist.
