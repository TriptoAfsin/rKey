// The download that fits the visitor's computer. Worked out in the browser after the page loads,
// so the prerendered page (and anyone without JavaScript) keeps the link to #download.
// rKey is Windows only, so the question is x64 or Arm64, and everyone else is told plainly.
import { useEffect, useState } from "react";
import { RELEASE, mb, type Asset } from "./content";

export type OS = "windows" | "mac" | "linux" | "mobile";
/** `arm` is null when the browser doesn't say (Firefox, and Chrome before the hints answer). */
export type System = { os: OS; arm: boolean | null };

type UaData = { getHighEntropyValues?: (hints: string[]) => Promise<{ architecture?: string }> };

async function detect(): Promise<System | null> {
  const ua = navigator.userAgent;
  if (/Android|iPhone|iPad|iPod|Mobile/i.test(ua)) return { os: "mobile", arm: null };
  const os: OS | null = /Windows/i.test(ua) ? "windows" : /Mac OS X|Macintosh/i.test(ua) ? "mac" : /Linux|X11|CrOS/i.test(ua) ? "linux" : null;
  if (!os) return null;
  // An iPad asking for the desktop site says "Macintosh" but has a touch screen.
  if (os === "mac" && navigator.maxTouchPoints > 1) return { os: "mobile", arm: null };
  let arm: boolean | null = /aarch64|arm64/i.test(ua) ? true : null;
  const uad = (navigator as Navigator & { userAgentData?: UaData }).userAgentData;
  if (uad?.getHighEntropyValues) {
    try {
      const v = await uad.getHighEntropyValues(["architecture"]);
      if (v.architecture) arm = v.architecture.toLowerCase().startsWith("arm");
    } catch {
      // Keep what the user agent said.
    }
  }
  return { os, arm };
}

export function useSystem(): System | null {
  const [sys, setSys] = useState<System | null>(null);
  useEffect(() => {
    let live = true;
    detect().then((s) => live && setSys(s));
    return () => {
      live = false;
    };
  }, []);
  return sys;
}

/** The installer to offer first on Windows. Unknown architecture gets x64, the common case. */
function fileFor(sys: System): Asset | undefined {
  const a = RELEASE.assets;
  if (sys.os !== "windows") return undefined;
  return sys.arm ? (a.arm64Setup ?? a.x64Setup) : a.x64Setup;
}

/** The hero's main button: straight to the installer on Windows, else to #download. */
export function useDownload() {
  const sys = useSystem();
  const file = sys && fileFor(sys);
  if (sys && file) {
    const arch = file === RELEASE.assets.arm64Setup ? "Arm64" : "x64";
    return { href: file.url, label: `Download for Windows`, arch, size: mb(file.size), sys };
  }
  return { href: "#download", label: "Download for Windows", arch: null, size: null, sys };
}
