# SPDX-License-Identifier: GPL-3.0-or-later
"""Builds rKey's MSIX package for the Microsoft Store (release.yml runs this).

  dist/msix-<arch>/                 the package layout. To try it without
                                    signing (Developer Mode on):
                                    Add-AppxPackage -Register dist\\msix-x64\\AppxManifest.xml
  dist/rKey_<version>_<arch>.msix   the file to upload in Partner Center. It is
                                    not signed: the Store signs it.

The manifest is packaging/windows/msix/AppxManifest.xml. The tiles and Store
logos are drawn from assets/icon/rkey-1024.png (tools/make_icons.py), with
plated, unplated and scale-200 variants indexed by makepri, so the taskbar and
Start show sharp icons. makepri and makeappx come from the Windows SDK.

Run after a release build:
  python tools/package_msix.py <version> [x64|arm64] [folder with rkey.exe and rkey-settings.exe]
"""
import pathlib
import re
import shutil
import subprocess
import sys

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"
MASTER = ROOT / "assets" / "icon" / "rkey-1024.png"
MANIFEST = ROOT / "packaging" / "windows" / "msix" / "AppxManifest.xml"


def sdk_tool(name: str) -> pathlib.Path:
    """The newest Windows SDK's x64 copy of `name`."""
    found = shutil.which(name)
    if found:
        return pathlib.Path(found)
    bins = pathlib.Path(r"C:\Program Files (x86)\Windows Kits\10\bin")
    versions = sorted(
        (p for p in bins.glob("10.*") if (p / "x64" / name).is_file()),
        key=lambda p: [int(x) for x in p.name.split(".")],
    )
    if not versions:
        sys.exit(f"{name} not found: install the Windows SDK")
    return versions[-1] / "x64" / name


def msix_version(v: str) -> str:
    """0.1.1 or 0.1.1-dev -> 0.1.1.0 (the Store owns the fourth number)."""
    nums = [int(n) for n in re.findall(r"\d+", v.split("-")[0])[:3]]
    nums += [0] * (3 - len(nums))
    return ".".join(map(str, nums)) + ".0"


def square(size: int, pad: float = 0.0) -> Image.Image:
    """The icon on a transparent square, with `pad` of the side left empty."""
    icon = Image.open(MASTER).convert("RGBA")
    inner = round(size * (1 - 2 * pad))
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    out.alpha_composite(icon.resize((inner, inner), Image.LANCZOS), ((size - inner) // 2, (size - inner) // 2))
    return out


def wide(w: int, h: int) -> Image.Image:
    icon = Image.open(MASTER).convert("RGBA")
    s = round(h * 0.6)
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    out.alpha_composite(icon.resize((s, s), Image.LANCZOS), ((w - s) // 2, (h - s) // 2))
    return out


def write_assets(assets: pathlib.Path) -> None:
    assets.mkdir(parents=True, exist_ok=True)
    # Tiles, at 100 % and 200 % scale. Tiles keep a margin; small icons fill.
    for name, size, pad in [("Square150x150Logo", 150, 0.18), ("SmallTile", 71, 0.14), ("StoreLogo", 50, 0.0)]:
        square(size, pad).save(assets / f"{name}.png")
        square(size * 2, pad).save(assets / f"{name}.scale-200.png")
    wide(310, 150).save(assets / "Wide310x150Logo.png")
    wide(620, 300).save(assets / "Wide310x150Logo.scale-200.png")
    # The app list and taskbar icon: plain sizes, plated and unplated.
    square(44).save(assets / "Square44x44Logo.png")
    square(88).save(assets / "Square44x44Logo.scale-200.png")
    for t in (16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256):
        img = square(t)
        img.save(assets / f"Square44x44Logo.targetsize-{t}.png")
        img.save(assets / f"Square44x44Logo.targetsize-{t}_altform-unplated.png")
        img.save(assets / f"Square44x44Logo.targetsize-{t}_altform-lightunplated.png")


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    version = sys.argv[1]
    arch = sys.argv[2] if len(sys.argv) > 2 else "x64"
    src = pathlib.Path(sys.argv[3]) if len(sys.argv) > 3 else ROOT / "target" / "release"
    for exe in ("rkey.exe", "rkey-settings.exe"):
        if not (src / exe).is_file():
            sys.exit(f"{src / exe} not found: build the release first")

    layout = DIST / f"msix-{arch}"
    if layout.exists():
        shutil.rmtree(layout)
    layout.mkdir(parents=True)
    for exe in ("rkey.exe", "rkey-settings.exe"):
        shutil.copy2(src / exe, layout / exe)
    shutil.copy2(ROOT / "LICENSE", layout / "LICENSE.txt")
    write_assets(layout / "Assets")

    manifest = MANIFEST.read_text(encoding="utf-8")
    manifest = manifest.replace("@VERSION@", msix_version(version)).replace("@ARCH@", arch)
    (layout / "AppxManifest.xml").write_text(manifest, encoding="utf-8")

    # resources.pri, so Windows picks the right scale and the unplated icons.
    makepri = sdk_tool("makepri.exe")
    cfg = DIST / f"priconfig-{arch}.xml"
    subprocess.run([str(makepri), "createconfig", "/cf", str(cfg), "/dq", "en-US", "/pv", "10.0.0", "/o"],
                   check=True, capture_output=True)
    # One resources.pri for every scale: no split into resource packages.
    text = cfg.read_text(encoding="utf-8")
    text = "\n".join(line for line in text.splitlines() if "autoResourcePackage" not in line)
    cfg.write_text(text, encoding="utf-8")
    subprocess.run([str(makepri), "new", "/pr", str(layout), "/cf", str(cfg), "/mn", str(layout / "AppxManifest.xml"),
                    "/of", str(layout / "resources.pri"), "/o"], check=True, capture_output=True)
    cfg.unlink(missing_ok=True)

    out = DIST / f"rKey_{version}_{arch}.msix"
    out.unlink(missing_ok=True)
    r = subprocess.run([str(sdk_tool("makeappx.exe")), "pack", "/d", str(layout), "/p", str(out), "/o"],
                       capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(f"makeappx failed:\n{r.stdout}\n{r.stderr}")
    print(f"{out}  {out.stat().st_size / 1e6:.1f} MB  (version {msix_version(version)}, {arch})")


if __name__ == "__main__":
    main()
