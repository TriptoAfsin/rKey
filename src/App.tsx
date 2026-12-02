import { useEffect, useRef, useState, type ReactNode } from "react";
import { RELEASE, SITE, PERF, CLI, STARTS, FROM_WINHOTKEY, AND_MORE, TOUR, mb, type Asset } from "./content";
import { Mark, GitHub, ArrowRight, Download, Copy, Check, WinKey } from "./components/Icons";
import { StarCount, repoLabel, useStars } from "./components/Stars";
import { useDownload, useSystem } from "./download";
import { AppSwitcher } from "./components/AppSwitcher";

function Nav() {
  const stars = useStars();
  const [scrolled, setScrolled] = useState(false);
  useEffect(() => {
    const on = () => setScrolled(window.scrollY > 8);
    on();
    window.addEventListener("scroll", on, { passive: true });
    return () => window.removeEventListener("scroll", on);
  }, []);
  return (
    <header className="nav" data-scrolled={scrolled}>
      <div className="nav-inner">
        <div className="brand-group">
          <a className="brand" href="#top" aria-label="rKey, back to top">
            <Mark /> <span>rKey</span>
          </a>
          <AppSwitcher current="rkey" />
        </div>
        <nav aria-label="Sections" className="nav-links">
          <a href="#screenshots">Screenshots</a>
          <a href="#features">Features</a>
          <a href="#light">How light</a>
          <a href="#cli">Command line</a>
          <a href={SITE.changelog}>Changelog</a>
        </nav>
        <a className="icon-link icon-link--stars" href={SITE.repo} aria-label={repoLabel("rKey", stars)}>
          <GitHub />
          <StarCount stars={stars} />
        </a>
        <a className="btn btn-solid btn-sm" href="#download">
          Download
        </a>
      </div>
    </header>
  );
}

function Cap({ children, wide }: { children: ReactNode; wide?: boolean }) {
  return <kbd className={wide ? "cap cap-wide" : "cap"}>{children}</kbd>;
}

function Keys({ size = "lg" }: { size?: "lg" | "sm" }) {
  return (
    <span className={`keys keys-${size}`} aria-hidden="true">
      <Cap wide>
        <WinKey /> Win
      </Cap>
      <span className="plus">+</span>
      <Cap wide>Ctrl</Cap>
      <span className="plus">+</span>
      <Cap>F11</Cap>
    </span>
  );
}

function Hero() {
  const stars = useStars();
  const dl = useDownload();
  const elsewhere = dl.sys && dl.sys.os !== "windows";
  return (
    <section className="hero wrap" id="top" aria-labelledby="hero-title">
      <div className="hero-copy">
        <a className="release-pill" href={RELEASE.page}>
          <span className="dot" aria-hidden="true" />v{RELEASE.version} · Windows 10 and 11 · GPL-3.0
        </a>
        <h1 id="hero-title" className="hero-title">
          Global hotkeys for Windows.
        </h1>
        <p className="hero-lede">A modern, lighter replacement for WinHotKey, written in Rust.</p>
        <p className="hero-sub">
          Press a key combination anywhere in Windows and rKey launches an app, opens a file, folder or web page, types
          text, or moves and resizes the window you're in.
        </p>
        <div className="cta-row">
          <a className="btn btn-solid" href={dl.href}>
            <Download />
            {dl.label}
            {dl.size && (
              <span className="btn-meta">
                {dl.arch} · {dl.size} MB
              </span>
            )}
          </a>
          <a className="btn btn-ghost" href={SITE.repo} aria-label={repoLabel("rKey", stars)}>
            <GitHub /> View on GitHub
            <StarCount stars={stars} />
          </a>
        </div>
        {elsewhere ? (
          <p className="cta-note cta-warn" role="note">
            rKey runs on Windows only (Windows 10 and 11, Intel, AMD or Arm). There is no macOS or Linux version.
          </p>
        ) : dl.size ? (
          <p className="cta-note">
            {dl.arch === "Arm64" ? "Windows on Arm installer." : "Installer for Intel and AMD."} Not your PC?{" "}
            <a href="#download">All downloads</a>
          </p>
        ) : (
          <p className="cta-note">For Windows 10 and 11, on Intel, AMD or Arm.</p>
        )}
      </div>

      <figure className="key-stage">
        <Keys />
        <figcaption>
          <span className="sr-only">Windows key plus Ctrl plus F11: </span>
          This one opens the rKey window. Every other shortcut is yours to choose.
        </figcaption>
      </figure>
    </section>
  );
}

function Tour() {
  const [active, setActive] = useState(0);
  const tabs = useRef<(HTMLButtonElement | null)[]>([]);
  const go = (n: number) => {
    const next = (n + TOUR.length) % TOUR.length;
    setActive(next);
    tabs.current[next]?.focus();
  };
  return (
    <section className="wrap tour" id="screenshots" aria-labelledby="tour-title">
      <div className="section-head rise">
        <h2 id="tour-title">See it before you install it.</h2>
        <p>The real rKey on Windows 11, in your light or dark setting. The hotkeys are made up; yours start empty.</p>
      </div>
      <div className="tour-tabs" role="tablist" aria-label="Screenshots">
        {TOUR.map((t, n) => (
          <button
            key={t.id}
            ref={(el) => {
              tabs.current[n] = el;
            }}
            type="button"
            role="tab"
            id={`tour-tab-${t.id}`}
            className="tour-tab"
            aria-selected={n === active}
            aria-controls={`tour-${t.id}`}
            tabIndex={n === active ? 0 : -1}
            onClick={() => setActive(n)}
            onKeyDown={(e) => {
              if (e.key === "ArrowRight") go(n + 1);
              else if (e.key === "ArrowLeft") go(n - 1);
              else if (e.key === "Home") go(0);
              else if (e.key === "End") go(TOUR.length - 1);
              else return;
              e.preventDefault();
            }}
          >
            {t.tab}
          </button>
        ))}
      </div>
      {TOUR.map((t, n) => (
        <figure
          key={t.id}
          className="tour-shot"
          id={`tour-${t.id}`}
          role="tabpanel"
          aria-labelledby={`tour-tab-${t.id}`}
          hidden={n !== active}
        >
          <picture>
            <source
              media="(prefers-color-scheme: dark)"
              srcSet={`/screenshots/${t.id}-dark-640.webp 640w, /screenshots/${t.id}-dark.webp 1278w`}
              sizes="(min-width: 1240px) 1200px, 100vw"
            />
            <img
              src={`/screenshots/${t.id}-light.webp`}
              srcSet={`/screenshots/${t.id}-light-640.webp 640w, /screenshots/${t.id}-light.webp 1278w`}
              sizes="(min-width: 1240px) 1200px, 100vw"
              width={1278}
              height={787}
              alt={t.alt}
              loading={n === 0 ? "eager" : "lazy"}
              decoding="async"
            />
          </picture>
          <figcaption>{t.note}</figcaption>
        </figure>
      ))}
    </section>
  );
}

function Features() {
  return (
    <section className="wrap features" id="features" aria-labelledby="features-title">
      <div className="section-head rise">
        <h2 id="features-title">Everything WinHotKey does, and more.</h2>
        <p>
          WinHotKey's shape, made modern. If you're switching, you'll know where everything is, and rKey imports your
          hotkeys in one click.
        </p>
      </div>
      <div className="feature-grid">
        <div className="feature-col rise">
          <h3>Everything from WinHotKey</h3>
          <ul className="ticks">
            {FROM_WINHOTKEY.map((f) => (
              <li key={f}>{f}</li>
            ))}
          </ul>
        </div>
        <div className="feature-col rise">
          <h3>And more</h3>
          <ul className="ticks">
            {AND_MORE.map((f) => (
              <li key={f}>{f}</li>
            ))}
          </ul>
        </div>
      </div>
    </section>
  );
}

function Light() {
  return (
    <section className="wrap light" id="light" aria-labelledby="light-title">
      <div className="section-head rise">
        <h2 id="light-title">How light is it?</h2>
        <p>
          rKey is two programs. <code>rkey.exe</code> stays running and does the work, with no UI framework at all.{" "}
          <code>rkey-settings.exe</code> is the window you edit hotkeys in; it exits when you close it, so it uses no
          memory the rest of the time.
        </p>
      </div>
      <div className="perf-table rise" role="table" aria-label="Idle, with hotkeys registered: rKey 0.1.0 and WinHotKey 0.70">
        <div className="perf-row perf-head" role="row">
          <span role="columnheader">Idle, with hotkeys registered</span>
          <span role="columnheader">rKey 0.1.0</span>
          <span role="columnheader">WinHotKey 0.70</span>
        </div>
        {PERF.map((p) => {
          const max = p.bar ? Math.max(...p.bar) : 1;
          return (
            <div className="perf-row" role="row" key={p.label}>
              <span role="rowheader" className="perf-label">
                {p.label}
              </span>
              <span role="cell" className="perf-cell perf-us">
                <b className="mono">{p.rkey}</b>
                {p.bar && <i className="bar bar-us" style={{ width: `${(p.bar[0] / max) * 100}%` }} />}
              </span>
              <span role="cell" className="perf-cell">
                <b className="mono">{p.whk}</b>
                {p.bar && <i className="bar" style={{ width: `${(p.bar[1] / max) * 100}%` }} />}
              </span>
            </div>
          );
        })}
      </div>
      <p className="source rise">
        Measured side by side by <a href={SITE.bench}>tools/bench.ps1</a> on a Windows 11 desktop (AMD Ryzen 9 9900X) on
        27 November 2026, 16 hotkeys each. Private bytes is the fair comparison: Task Manager's “Memory” column is the
        private working set, which Windows trims the longer a program sits idle. The settings window draws with the
        GPU, which costs memory while it's open; that is why it is a separate program.{" "}
        <a href={SITE.perf}>More in the README</a>
      </p>
    </section>
  );
}

function Starts() {
  return (
    <section className="wrap starts" aria-labelledby="starts-title">
      <div className="section-head rise">
        <h2 id="starts-title">Starts the way you want.</h2>
        <p>
          Settings › Starts with Windows. The hotkeys themselves always run in your session, because Windows only gives
          the keyboard to programs on your desktop; the service is what keeps them running.
        </p>
      </div>
      <ol className="start-grid">
        {STARTS.map((s) => (
          <li className="start rise" key={s.title}>
            <h3>{s.title}</h3>
            <p>{s.body}</p>
          </li>
        ))}
      </ol>
    </section>
  );
}

function CopyLine({ text }: { text: string }) {
  const [done, setDone] = useState(false);
  const t = useRef<number>(undefined);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setDone(true);
      window.clearTimeout(t.current);
      t.current = window.setTimeout(() => setDone(false), 1600);
    } catch {
      /* clipboard refused; the text stays selectable */
    }
  };
  return (
    <div className="copy-line">
      <code>{text}</code>
      <button type="button" className="copy-btn" onClick={copy} aria-label={done ? "Copied" : "Copy command"} data-done={done}>
        <span className="copy-icons" aria-hidden="true">
          <Copy />
          <Check />
        </span>
      </button>
    </div>
  );
}

function Cli() {
  return (
    <section className="wrap cli" id="cli" aria-labelledby="cli-title">
      <div className="cli-copy rise">
        <h2 id="cli-title">A command line, for scripts and agents.</h2>
        <p>
          <code>rkey.exe</code> doubles as a command line. Add <code>--json</code> for output scripts and AI agents can
          read. Exit codes: 0 ok, 1 failed, 2 wrong usage, 3 not found.
        </p>
        <h3>Your hotkeys are a text file</h3>
        <p>
          They live in <code>%APPDATA%\rKey\config.toml</code>. rKey reloads it the moment it changes, so you can edit it
          by hand, keep it in a dotfiles repo, or copy it to another PC.
        </p>
      </div>
      <div className="cli-side rise">
        <p className="label">Is a shortcut free?</p>
        <CopyLine text="rkey check Win+Alt+K" />
        <pre className="code" aria-label="rKey commands from the README">
          <code>{CLI}</code>
        </pre>
      </div>
    </section>
  );
}

function DlLink({ a, label }: { a?: Asset; label: string }) {
  if (!a) return null;
  return (
    <a className="dl" href={a.url}>
      <span className="dl-label">{label}</span>
      <span className="dl-meta mono">{mb(a.size)} MB</span>
      <ArrowRight />
    </a>
  );
}

function Downloads() {
  const a = RELEASE.assets;
  const sys = useSystem();
  const win = sys?.os === "windows";
  const arm = win && sys.arm === true;
  const x64 = win && sys.arm === false;
  const yours = (on: boolean) => (on ? { "data-yours": "" } : {});
  const date = new Date(RELEASE.date + "T00:00:00Z").toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  });
  return (
    <section className="wrap downloads" id="download" aria-labelledby="dl-title">
      <div className="section-head rise">
        <h2 id="dl-title">Download rKey.</h2>
        <p>
          Version {RELEASE.version}, released {date}. Free software under the GPL-3.0-or-later.{" "}
          <a href={RELEASE.page}>Release notes</a>
        </p>
      </div>
      {sys && !win && (
        <p className="os-note" role="note">
          rKey is for Windows only. You're on {sys.os === "mac" ? "macOS" : sys.os === "linux" ? "Linux" : "a phone or tablet"}, and there is no
          version for it. These downloads run on Windows 10 and 11.
        </p>
      )}
      <div className="dl-grid">
        <div className="dl-col rise" {...yours(x64)}>
          <h3>
            Intel or AMD <span className="arch mono">x64</span>
            {x64 && <span className="yours-tag">Your PC</span>}
          </h3>
          <p className="dl-for">Windows 10 or 11</p>
          <DlLink a={a.x64Setup} label="Installer (.exe)" />
          <DlLink a={a.x64Portable} label="Portable (.zip)" />
        </div>
        <div className="dl-col rise" {...yours(arm)}>
          <h3>
            Arm <span className="arch mono">arm64</span>
            {arm && <span className="yours-tag">Your PC</span>}
          </h3>
          <p className="dl-for">Windows 11 on Arm (Snapdragon)</p>
          <DlLink a={a.arm64Setup} label="Installer (.exe)" />
          <DlLink a={a.arm64Portable} label="Portable (.zip)" />
        </div>
      </div>
      <div className="install-notes">
        <div className="rise">
          <h3>Installer</h3>
          <p>
            Installs rKey to <code>C:\Program Files\rKey</code>, so Windows asks for administrator rights once. Your
            hotkeys stay yours, in <code>%APPDATA%\rKey</code>. On a first install it can start rKey when you sign in and
            import your WinHotKey hotkeys. To update, run the new installer over the old one, even while rKey is running.
          </p>
        </div>
        <div className="rise">
          <h3>Portable zip</h3>
          <p>
            Unzip it anywhere (a USB stick works) and run <code>rkey.exe</code>. The <code>config.toml</code> beside it
            keeps your hotkeys in that folder instead of in <code>%APPDATA%\rKey</code>.
          </p>
        </div>
        <div className="rise">
          <h3>“Windows protected your PC”?</h3>
          <p>
            The downloads aren't code-signed yet, so SmartScreen may warn you. Choose More info, then Run anyway.
          </p>
        </div>
      </div>
      {a.checksums && (
        <p className="checksums">
          Check what you downloaded against the SHA-256 of every file in <a href={a.checksums.url}>SHA256SUMS.txt</a>.
        </p>
      )}
      <div className="first-run rise">
        <h3>First run</h3>
        <ol>
          <li>
            rKey sits in the tray, next to the clock. Double-click its icon, or press <Keys size="sm" />
            <span className="sr-only">Windows key plus Ctrl plus F11</span>, to open the rKey window.
          </li>
          <li>
            Coming from WinHotKey? Quit it and turn off its <i>Run on Windows startup</i>, or the two will fight over the
            same keys.
          </li>
          <li>Choose New hotkey, press the keys you want, pick what rKey should do, and save. It works straight away.</li>
        </ol>
      </div>
    </section>
  );
}

function Footer() {
  return (
    <footer className="footer">
      <div className="wrap footer-inner">
        <p className="footer-statement">
          <Mark size={32} /> rKey
        </p>
        <p className="footer-by">
          By <a href="https://github.com/TriptoAfsin">TriptoAfsin</a>. rKey collects no personal data and makes no
          network requests of its own.
        </p>
        <nav className="footer-links" aria-label="Footer">
          <a href={SITE.repo}>GitHub</a>
          <a href={SITE.changelog}>Changelog</a>
          <a href={SITE.privacy}>Privacy</a>
          <a href={SITE.terms}>Terms</a>
          <a href={SITE.license}>GPL-3.0 licence</a>
          <a href={SITE.build}>Build it yourself</a>
        </nav>
      </div>
    </footer>
  );
}

export default function App() {
  return (
    <>
      <a className="skip" href="#main">
        Skip to content
      </a>
      <Nav />
      <main id="main">
        <Hero />
        <Tour />
        <Features />
        <Light />
        <Starts />
        <Cli />
        <Downloads />
      </main>
      <Footer />
    </>
  );
}
