# rKey website

This is the `landing` branch of [TriptoAfsin/rKey](https://github.com/TriptoAfsin/rKey). It holds **only** the website at <https://rkey.t21.dev>. The app lives on `main`.

This branch is an orphan. Never merge it with `main`.

## Stack

- React 19 + TypeScript + Vite, prerendered to static HTML at build time (`src/entry-server.tsx` → `scripts/prerender.mjs`), then hydrated.
- Plain CSS with tokens in `src/styles/tokens.css`, taken from the light and dark tokens in `DESIGN.md` on `main`. The page follows the visitor's system mode, as the app does.
- Type: Segoe UI Variable from the system, as `DESIGN.md` asks (other systems fall back to their own UI font). Cascadia Mono is bundled for code, so the page makes no third-party requests.
- Cloudflare Workers static assets (`wrangler.jsonc`), custom domain `rkey.t21.dev`.

## Commands

```bash
npm install
npm run dev       # local dev server
npm run build     # fetch latest release, typecheck, build, prerender
npm run check     # verify SEO tags, OG image, sitemap, alt text in dist/
npm run og        # re-render public/og.png from the release data (Windows: uses Segoe UI from C:\Windows\Fonts)
npm run icons     # re-render the PNG icons from scripts/assets/rkey.svg
npm run deploy    # build and `wrangler deploy` (needs `wrangler login`)
```

## Content that comes from the app

- **Release data.** `scripts/release.mjs` asks the GitHub API for the latest release at build time and writes `src/release.json`: the version, date, and the x64 and arm64 installers and portable zips with their sizes, plus `SHA256SUMS.txt`. If GitHub is unreachable, the committed `release.json` is used.
- **Windows only.** rKey ships for Windows 10 and 11 on x64 and arm64. `src/download.ts` picks the arm64 installer when the browser reports an Arm CPU, x64 otherwise, and tells macOS, Linux and phone visitors plainly that there is no version for them.
- **Copy and numbers.** Every sentence and figure is from `README.md` on `main` (features, the "How light is it?" table, the command line, how rKey starts, install notes). Do not add a feature or number that is not there. When the README's perf table changes, update `PERF` in `src/content.ts`.
- **Icons.** `scripts/assets/rkey.svg` and `public/icon.svg` are copies of `assets/icon/rkey.svg`; `public/favicon.ico` is `packaging/windows/rkey.ico`. Copy them again when the icon changes, then `npm run icons` and `npm run og`.
- **Screenshots.** There are none yet: `main` has no screenshots of the real app, only the design prototype. The hero draws the Win + Ctrl + F11 keycaps (the shortcut that opens rKey) instead. When real screenshots exist, add them as WebP under `public/screenshots/`.

## Deploying

`npm run deploy`, logged in to the Cloudflare account that owns `t21.dev`. Or Workers Builds: connect this repository, set the production branch to `landing`, build command `npm run build`, deploy command `npx wrangler deploy`. Re-run the build after each app release so the version and download links update.

## SEO

`index.html` carries the title, description, canonical, Open Graph and Twitter tags and a JSON-LD `SoftwareApplication`; `scripts/prerender.mjs` fills in the version and size, and writes `404.html` and `sitemap.xml`. `public/robots.txt` points at the sitemap. `npm run check` fails if any of that is missing.
