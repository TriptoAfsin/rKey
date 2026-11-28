import release from "./release.json";

const GH = "https://github.com/TriptoAfsin/rKey";

export const SITE = {
  url: "https://rkey.t21.dev",
  repo: GH,
  readme: `${GH}#readme`,
  perf: `${GH}#how-light-is-it`,
  bench: `${GH}/blob/main/tools/bench.ps1`,
  changelog: `${GH}/blob/main/CHANGELOG.md`,
  privacy: `${GH}/blob/main/PRIVACY.md`,
  terms: `${GH}/blob/main/TERMS.md`,
  license: `${GH}/blob/main/LICENSE`,
  build: `${GH}#build-it-yourself`,
};

export type Asset = { name: string; url: string; size: number };
type Assets = Partial<Record<"x64Setup" | "x64Portable" | "arm64Setup" | "arm64Portable" | "checksums", Asset>>;
export const RELEASE = release as { version: string; date: string; page: string; assets: Assets };

/** Bytes to MB the way Windows Explorer shows it (MiB), one decimal. */
export const mb = (bytes: number) => (bytes / 1048576).toFixed(1);

export const installerMB = RELEASE.assets.x64Setup ? mb(RELEASE.assets.x64Setup.size) : "5.4";

// Every line below is from the README's "What it does" section on main.
export const FROM_WINHOTKEY: string[] = [
  "Alt, Ctrl, Shift and Windows with any key",
  "Launch an app with parameters, a start-in folder, and a normal, minimized or maximized window",
  "Open a document or a folder",
  "Type text, key by key or pasted",
  "Maximize, minimize, restore or toggle the current window",
  "Windows' own shortcuts listed, read-only",
  "Start with Windows, tray icon",
  "Imports your WinHotKey hotkeys in one click",
];

export const AND_MORE: string[] = [
  "Press the shortcut to record it instead of ticking boxes",
  "Warns before you save when a shortcut clashes with another of yours, a Windows shortcut, or a program that already holds it",
  "Window positions: halves, quarters, centre, next monitor, keep on top, close, or a custom position captured from a real window, adjusted for each monitor's scaling. Launched apps can open in a set position too",
  "A keyboard view that shows which keys are yours, Windows', or free, for each modifier",
  "Turn hotkeys off without deleting them, and hotkeys that only work in one app",
  "Removing a hotkey asks first, and you can undo it right after",
  "Open a web page, run a command hidden, switch to an app that's already open",
  "Volume and media keys",
  "Text with {date}, {time} and {clipboard}",
  "Light and dark mode, following Windows, with Windows' accent colour or one of seven others",
  "Interface size (90 to 125 %) and text size, for high-resolution screens or easier reading",
  "Smooth, quick motion in dialogs and views, off with one switch (or with Windows' Animation effects)",
  "A command line for scripts and AI agents",
];

// The README's "How light is it?" table (tools/bench.ps1, 27 November 2026, rKey 0.1.0 vs WinHotKey 0.70).
export const PERF: { label: string; rkey: string; whk: string; bar?: [number, number] }[] = [
  { label: "Private bytes (memory only this program uses)", rkey: "1,720 KB", whk: "2,704 KB", bar: [1720, 2704] },
  { label: "CPU while idle", rkey: "0 %", whk: "0 %" },
  { label: "Handles", rkey: "143", whk: "280", bar: [143, 280] },
  { label: "Size of the program that stays running", rkey: "790 KB", whk: "470 KB (WinHotKey.exe)", bar: [790, 470] },
  { label: "The settings window", rkey: "104 MB while open, 0 once closed", whk: "940 KB program, while open" },
];

// The README's "Command line" block.
export const CLI = `rkey list --json              your hotkeys and whether each one works
rkey check Win+Alt+K          is a shortcut free?
rkey run <id>                 run a hotkey's action now
rkey import winhotkey         copy your WinHotKey hotkeys in
rkey pause | resume | reload  tell the running rKey what to do
rkey startup enable --elevated
rkey capture --json           click a window, get its position
rkey --help                   everything else`;

// The README's "How rKey starts" list.
export const STARTS: { title: string; body: string }[] = [
  {
    title: "When I sign in",
    body: "The default. The small rkey.exe starts when you sign in. No admin rights needed.",
  },
  {
    title: "When I sign in, with admin rights",
    body: "Hotkeys also type into and move admin windows. Windows asks for admin rights once, never at sign-in.",
  },
  {
    title: "As a Windows service",
    body: "The rKey service starts with Windows, starts rKey for whoever signs in, and starts it again within a second if it ever stops, even after Exit.",
  },
];
