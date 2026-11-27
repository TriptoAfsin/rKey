# rKey privacy policy

*Last updated 27 November 2026.*

rKey collects nothing about you and sends nothing anywhere.

- **No network.** rKey makes no network requests of its own: no update checks, analytics, telemetry, crash reports or ads. It goes online only when one of *your* hotkeys opens a web page, and then it's your browser that connects.
- **Your hotkeys stay on your PC.** They're saved in `config.toml` in `%APPDATA%\rKey` (in the Microsoft Store version, Windows keeps that folder inside the app's own storage). rKey also keeps `status.json` (which hotkeys it could register), `window.json` (where its window was) and a small `rkey.log` of its own errors there. Nothing leaves the folder.
- **What it reads.** To import from WinHotKey, it reads WinHotKey's settings in your registry, only when you ask. To show the right state, it reads which app is in front when you have hotkeys that work in one app only. Its clash check asks Windows which shortcuts are taken.
- **What it does for you.** Hotkeys run the actions you set up: starting programs, opening files, folders and web pages, typing the text you wrote, and moving the window in front. Text from `{clipboard}` is read only when that hotkey runs, and goes nowhere else.
- **No account.** There's nothing to sign in to.

Uninstalling removes rKey; delete `%APPDATA%\rKey` to remove your hotkeys too.

Questions: [github.com/TriptoAfsin/rKey/issues](https://github.com/TriptoAfsin/rKey/issues).
