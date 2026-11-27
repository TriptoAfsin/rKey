# rKey privacy policy

*Last updated 27 November 2026. Applies to rKey 0.1 and later, from GitHub, winget or the Microsoft Store.*

rKey is a hotkey app for Windows, made by Tripto Afsin (publisher name *TriptoAfsin*). This policy says what rKey does with information on your PC. The short version: **rKey collects no personal data, sends nothing anywhere, and has no servers.**

## What rKey collects

Nothing. rKey has no analytics, telemetry, crash reporting, advertising, tracking or account. The developer receives no information about you or how you use rKey.

## Network

rKey makes no network requests of its own: no update checks and no "phone home". It goes online only when one of *your* hotkeys opens a web page, or when you choose a link in Settings › About. Then it's your browser that connects, under your browser's own privacy policy.

## What rKey keeps on your PC

All of it stays on your PC, in rKey's data folder: `%APPDATA%\rKey`, or the folder next to `rkey.exe` in the portable version. In the Microsoft Store version, Windows keeps this folder inside the app's own storage.

| File | What's in it |
|---|---|
| `config.toml` | Your hotkeys and settings, including any text, commands, file paths and web addresses you put in them |
| `config.toml.bak` | The previous version of that file |
| `status.json` | Which hotkeys rKey could register, and which another program holds |
| `window.json` | Where the rKey window was on screen |
| `rkey.log` | rKey's own error messages |

If you choose **As a Windows service** under *Starts with Windows*, the service also writes `C:\ProgramData\rKey\service.log`. It records when the service started rKey, with Windows session and process numbers and error codes. It doesn't include your hotkeys or anything you type.

rKey never sends these files anywhere. You can read, edit or delete them at any time.

## What rKey reads, and when

- **Keyboard:** rKey asks Windows to tell it when *your* shortcuts are pressed (`RegisterHotKey`). It doesn't watch other key presses, and it never records what you type.
- **The window in front:** read when a hotkey moves or resizes it, and, if you have hotkeys that work in one app only, to know which app that is.
- **Clipboard:** read only when a hotkey whose text contains `{clipboard}` runs, to type that text. When a hotkey pastes text, rKey puts the text on the clipboard for that moment, then puts back what was there before.
- **WinHotKey settings:** read from your registry only when you ask rKey to import them.
- **App icons and window positions:** read only by the rKey window, to show them in your list and when you capture a position.

## What rKey does for you

Your hotkeys run the actions you set up: starting programs, opening files, folders and web pages, typing text you wrote, running commands, and moving windows. What those programs and sites do with your data is up to them.

## Permissions

- **Full trust (`runFullTrust`):** rKey is a regular Windows desktop app, which it needs to register hotkeys and control windows.
- **Start at sign-in:** a startup entry, Task Scheduler task or Windows service, only if you turn it on, and removed when you turn it off.

## Microsoft Store and downloads

If you install rKey from the Microsoft Store, Microsoft may collect data about installs, updates and app crashes under the [Microsoft Privacy Statement](https://privacy.microsoft.com/privacystatement). Downloads from GitHub fall under [GitHub's privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement). The developer may see the aggregate download and install counts these services provide, but nothing that identifies you.

## Children

rKey collects no data from anyone, including children under 13 (or the age that applies where you live).

## Keeping or deleting your data

Your data stays until you delete it. Uninstalling rKey removes the program. To remove your hotkeys and settings too, delete `%APPDATA%\rKey` (and `C:\ProgramData\rKey` if you used the service). The Microsoft Store version's folder is removed when you uninstall it.

Because the developer holds no data about you, there is nothing to request, correct or delete on their side. That covers rights under laws such as the GDPR and the CCPA.

## Changes

If this policy changes, the new version will be published here with a new date, and listed in the [changelog](CHANGELOG.md). The full history is in this repository's commits.

## Contact

Open an issue at [github.com/TriptoAfsin/rKey/issues](https://github.com/TriptoAfsin/rKey/issues). For something you'd rather not post publicly, use [a private security report](https://github.com/TriptoAfsin/rKey/security/advisories/new).
