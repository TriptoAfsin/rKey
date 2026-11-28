// Renders the PNG icons in public/ from scripts/assets/rkey.svg, a copy of
// assets/icon/rkey.svg on main. public/favicon.ico is packaging/windows/rkey.ico
// from main. Run `npm run icons` when the app icon changes.
import { readFile, writeFile } from "node:fs/promises";
import { Resvg } from "@resvg/resvg-js";

const root = new URL("..", import.meta.url);
const svg = await readFile(new URL("scripts/assets/rkey.svg", root), "utf8");
for (const [file, size] of [
  ["favicon-32.png", 32],
  ["apple-touch-icon.png", 180],
  ["icon-192.png", 192],
  ["icon-512.png", 512],
]) {
  const png = new Resvg(svg, { fitTo: { mode: "width", value: size } }).render().asPng();
  await writeFile(new URL(`public/${file}`, root), png);
}
console.log("icons: favicon-32, apple-touch-icon, icon-192, icon-512");
