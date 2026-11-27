# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes the Windows .ico files from assets/icon/*.svg (AGENTS.md rule 6).

Renders each SVG at every icon size in headless Microsoft Edge (a canvas, so
no image library is needed), then packs the PNGs into .ico files:

  packaging/windows/rkey.ico            app icon (exe, installer, window)
  packaging/windows/tray-light.ico      white glyph, for a dark taskbar
  packaging/windows/tray-dark.ico       dark glyph, for a light taskbar
  assets/icon/rkey-1024.png             the master for the MSIX tiles and Store logos

Run: python tools/make_icons.py
"""
import base64
import os
import pathlib
import re
import struct
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "packaging" / "windows"
EDGE_CANDIDATES = [
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
]

APP_SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
TRAY_SIZES = [16, 20, 24, 32, 40, 48]


def edge() -> str:
    for p in EDGE_CANDIDATES:
        if os.path.isfile(p):
            return p
    sys.exit("Microsoft Edge wasn't found; it renders the SVGs.")


def render(svg: str, sizes: list[int]) -> dict[int, bytes]:
    data = "data:image/svg+xml;base64," + base64.b64encode(svg.encode()).decode()
    page = f"""<!doctype html><meta charset="utf-8"><pre id="out"></pre><script>
const img = new Image();
img.onload = () => {{
  const lines = [];
  for (const s of {sizes}) {{
    const c = document.createElement('canvas'); c.width = s; c.height = s;
    const g = c.getContext('2d'); g.imageSmoothingQuality = 'high';
    g.drawImage(img, 0, 0, s, s);
    lines.push(s + ':' + c.toDataURL('image/png').split(',')[1]);
  }}
  document.getElementById('out').textContent = lines.join('\\n');
}};
img.src = "{data}";
</script>"""
    with tempfile.TemporaryDirectory() as tmp:
        html = pathlib.Path(tmp) / "render.html"
        html.write_text(page, encoding="utf-8")
        dom = subprocess.run(
            [edge(), "--headless", "--disable-gpu", "--virtual-time-budget=3000",
             f"--user-data-dir={tmp}", "--dump-dom", html.as_uri()],
            capture_output=True, text=True, timeout=120,
        ).stdout
    found = dict(re.findall(r"(\d+):([A-Za-z0-9+/=]+)", dom))
    out = {s: base64.b64decode(found[str(s)]) for s in sizes if str(s) in found}
    missing = [s for s in sizes if s not in out]
    if missing:
        sys.exit(f"Edge didn't render sizes {missing}")
    return out


def pack_ico(pngs: dict[int, bytes]) -> bytes:
    sizes = sorted(pngs)
    header = struct.pack("<HHH", 0, 1, len(sizes))
    offset = 6 + 16 * len(sizes)
    entries, blobs = b"", b""
    for s in sizes:
        png = pngs[s]
        dim = 0 if s >= 256 else s
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png), offset)
        offset += len(png)
        blobs += png
    return header + entries + blobs


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    app = (ROOT / "assets/icon/rkey.svg").read_text(encoding="utf-8")
    (OUT / "rkey.ico").write_bytes(pack_ico(render(app, APP_SIZES)))
    tray = (ROOT / "assets/icon/rkey-tray.svg").read_text(encoding="utf-8")
    # The 1024 px master that the MSIX tiles and Store logos are made from
    # (tools/package_msix.py).
    (ROOT / "assets/icon/rkey-1024.png").write_bytes(render(app, [1024])[1024])
    for name, colour in [("tray-light", "#FFFFFF"), ("tray-dark", "#1B1B1F")]:
        (OUT / f"{name}.ico").write_bytes(pack_ico(render(tray.replace("currentColor", colour), TRAY_SIZES)))
    for f in ["rkey.ico", "tray-light.ico", "tray-dark.ico"]:
        print(f"{OUT / f}  {(OUT / f).stat().st_size} bytes")


if __name__ == "__main__":
    main()
