// Renders public/og.png (1200x630) from an SVG with resvg: the app icon, the
// Win + Ctrl + F11 keycaps that open rKey, and the live version. Run `npm run og`
// after a release. It uses Segoe UI and Cascadia Mono from C:\Windows\Fonts
// (DESIGN.md's faces), so run it on Windows; the PNG is committed.
import { readFile, writeFile, access } from "node:fs/promises";
import { Resvg } from "@resvg/resvg-js";

const root = new URL("..", import.meta.url);
const release = JSON.parse(await readFile(new URL("src/release.json", root), "utf8"));
const fontDir = `${process.env.WINDIR || "C:\\Windows"}\\Fonts`;
const fonts = ["segoeui.ttf", "seguisb.ttf", "segoeuib.ttf", "CascadiaMono.ttf"].map((f) => `${fontDir}\\${f}`);
for (const f of fonts) await access(f);

// The icon, with its gradient ids made unique so it can sit inside another SVG.
const icon = (await readFile(new URL("scripts/assets/rkey.svg", root), "utf8"))
  .replace(/<\?xml[^>]*>/, "")
  .replace(/<!--[\s\S]*?-->/g, "")
  .replace(/id="(\w+)"/g, 'id="icon-$1"')
  .replace(/url\(#(\w+)\)/g, "url(#icon-$1)")
  .replace(/<svg[^>]*>/, "")
  .replace("</svg>", "");

// Dark tokens from DESIGN.md.
const C = { bg: "#121317", panel: "#0E0F12", line: "#26282F", text: "#ECEDF1", muted: "#A3A7B3", faint: "#8D919D", accent: "#7C9BFF", cap: "#24272F", capEdge: "#0A0B0E", capLine: "#363A44" };

function cap(x, y, w, label, win = false) {
  const h = 96;
  const glyph = win
    ? `<g transform="translate(${x + 30} ${y + 33})" fill="${C.accent}">
        <rect width="13" height="13" rx="1.5"/><rect x="16" width="13" height="13" rx="1.5"/>
        <rect y="16" width="13" height="13" rx="1.5"/><rect x="16" y="16" width="13" height="13" rx="1.5"/></g>`
    : "";
  const tx = win ? x + 72 : x + w / 2;
  return `<rect x="${x}" y="${y + 8}" width="${w}" height="${h}" rx="14" fill="${C.capEdge}"/>
  <rect x="${x}" y="${y}" width="${w}" height="${h}" rx="14" fill="${C.cap}" stroke="${C.capLine}" stroke-width="1.5"/>
  ${glyph}
  <text x="${tx}" y="${y + 60}" font-family="Segoe UI" font-weight="600" font-size="36" fill="${C.text}" text-anchor="${win ? "start" : "middle"}">${label}</text>`;
}

const keysY = 420;
const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630">
  <rect width="1200" height="630" fill="${C.bg}"/>
  <svg x="850" y="150" width="280" height="280" viewBox="0 0 256 256" opacity="0.95">${icon.replaceAll("icon-", "big-")}</svg>
  <text x="70" y="112" font-family="Segoe UI" font-weight="600" font-size="34" fill="${C.text}">rKey</text>
  <text font-family="Segoe UI" font-weight="600" font-size="78" fill="${C.text}" letter-spacing="-1.5">
    <tspan x="66" y="236">Global hotkeys</tspan>
    <tspan x="66" y="322">for Windows.</tspan>
  </text>
  <text x="70" y="${keysY - 44}" font-family="Segoe UI" font-size="28" fill="${C.muted}">A modern, lighter replacement for WinHotKey, written in Rust.</text>
  ${cap(70, keysY, 180, "Win", true)}
  <text x="272" y="${keysY + 62}" font-family="Segoe UI" font-size="34" fill="${C.faint}">+</text>
  ${cap(308, keysY, 150, "Ctrl")}
  <text x="480" y="${keysY + 62}" font-family="Segoe UI" font-size="34" fill="${C.faint}">+</text>
  ${cap(516, keysY, 130, "F11")}
  <text x="70" y="592" font-family="Cascadia Mono" font-size="20" fill="${C.faint}">rkey.t21.dev · Windows 10 and 11 · x64 and Arm64 · v${release.version}</text>
</svg>`;

const png = new Resvg(svg, {
  fitTo: { mode: "width", value: 1200 },
  font: { fontFiles: fonts, loadSystemFonts: false, defaultFontFamily: "Segoe UI" },
})
  .render()
  .asPng();
await writeFile(new URL("public/og.png", root), png);
console.log(`og: public/og.png (${(png.length / 1024).toFixed(0)} KB, v${release.version})`);
