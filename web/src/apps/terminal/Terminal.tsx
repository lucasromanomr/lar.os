import "@xterm/xterm/css/xterm.css";
import { FitAddon } from "@xterm/addon-fit";
import { type ITheme, Terminal as XTerm } from "@xterm/xterm";
import { Plus, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { type TerminalConnection, connectTerminal } from "../../api/client";
import { t } from "../../i18n";
import { useSettings } from "../../settings/store";
import { useCommands, useWindow } from "../../shell/context";
import { Toolbar } from "../../shell/Toolbar";

type Status = "connecting" | "open" | "exited" | "failed";
type Tab = { id: number; status: Status; size: string };

const LIGHT: ITheme = {
  background: "#ffffff",
  foreground: "#1d1d1f",
  cursor: "#1d1d1f",
  cursorAccent: "#ffffff",
  selectionBackground: "#b4d5fe",
  black: "#000000",
  red: "#c91b00",
  green: "#00a600",
  yellow: "#a59f00",
  blue: "#0225c7",
  magenta: "#c930c7",
  cyan: "#00a5b2",
  white: "#c7c7c7",
  brightBlack: "#686868",
  brightRed: "#e5352b",
  brightGreen: "#28b446",
  brightYellow: "#b5a900",
  brightBlue: "#3e5bf0",
  brightMagenta: "#e140e0",
  brightCyan: "#00b8c9",
  brightWhite: "#ffffff",
};

const DARK: ITheme = {
  background: "#1c1c1e",
  foreground: "#e6e6e6",
  cursor: "#e6e6e6",
  cursorAccent: "#1c1c1e",
  selectionBackground: "#3f638b",
  black: "#000000",
  red: "#ff6159",
  green: "#3fd06a",
  yellow: "#e8d44d",
  blue: "#5d8dff",
  magenta: "#e07ff0",
  cyan: "#4fd6e6",
  white: "#d0d0d0",
  brightBlack: "#7a7a7a",
  brightRed: "#ff7b73",
  brightGreen: "#5ee08a",
  brightYellow: "#f3e36d",
  brightBlue: "#83a8ff",
  brightMagenta: "#ec9cf6",
  brightCyan: "#7ce4f0",
  brightWhite: "#ffffff",
};

function themeNow(): ITheme {
  return document.documentElement.dataset.theme === "dark" ? DARK : LIGHT;
}

/** One shell session bound to an xterm.js instance. */
function Pane({
  active,
  onStatus,
  registerClear,
}: {
  active: boolean;
  onStatus: (status: Status, size: string) => void;
  registerClear: (clear: () => void) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const term = useRef<XTerm | null>(null);
  const fit = useRef<FitAddon | null>(null);
  const conn = useRef<TerminalConnection | null>(null);
  const [generation, setGeneration] = useState(0);
  const [status, setStatus] = useState<Status>("connecting");
  const settings = useSettings();
  const onStatusRef = useRef(onStatus);
  onStatusRef.current = onStatus;
  const registerRef = useRef(registerClear);
  registerRef.current = registerClear;

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const xterm = new XTerm({
      fontFamily: getComputedStyle(document.documentElement).getPropertyValue("--font-mono").trim() || "monospace",
      fontSize: 13,
      lineHeight: 1.18,
      cursorBlink: true,
      cursorStyle: "block",
      allowProposedApi: false,
      macOptionIsMeta: true,
      scrollback: 5000,
      theme: themeNow(),
    });
    const fitter = new FitAddon();
    xterm.loadAddon(fitter);
    xterm.open(el);
    term.current = xterm;
    fit.current = fitter;
    registerRef.current(() => xterm.clear());
    try {
      fitter.fit();
    } catch {
      // Hidden tab: fitted when shown.
    }
    const report = (s: Status) => {
      setStatus(s);
      onStatusRef.current(s, `${xterm.cols}×${xterm.rows}`);
    };
    report("connecting");

    let disposed = false;
    void connectTerminal(xterm.cols, xterm.rows, {
      onOpen: () => !disposed && report("open"),
      onOutput: (bytes) => xterm.write(bytes),
      onExit: (code) => {
        xterm.write(`\r\n\x1b[2m${t("terminal.exited", { code: code ?? "—" })}\x1b[0m\r\n`);
        report("exited");
      },
      onClose: (opened) => {
        if (disposed) return;
        if (!opened) report("failed");
        else setStatus((s) => (s === "exited" ? s : "exited"));
      },
    }).then((c) => {
      if (disposed) c.close();
      else conn.current = c;
    });
    const input = xterm.onData((data) => conn.current?.input(data));
    const resize = xterm.onResize(({ cols, rows }) => {
      conn.current?.resize(cols, rows);
      onStatusRef.current("open", `${cols}×${rows}`);
    });
    const observer = new ResizeObserver(() => {
      if (el.offsetParent === null) return;
      try {
        fitter.fit();
      } catch {
        // Not measurable right now.
      }
    });
    observer.observe(el);

    return () => {
      disposed = true;
      observer.disconnect();
      input.dispose();
      resize.dispose();
      conn.current?.close();
      conn.current = null;
      xterm.dispose();
    };
  }, [generation]);

  // Follow light/dark changes.
  useEffect(() => {
    if (term.current) term.current.options.theme = themeNow();
  }, [settings.theme]);

  useEffect(() => {
    if (!active) return;
    requestAnimationFrame(() => {
      try {
        fit.current?.fit();
      } catch {
        // ignore
      }
      term.current?.focus();
    });
  }, [active]);

  return (
    <div className="term-pane" hidden={!active}>
      <div ref={host} className="term-host" />
      {(status === "failed" || status === "exited") && (
        <div className="term-overlay">
          <p>{t(status === "failed" ? "terminal.failed" : "terminal.ended")}</p>
          <button type="button" className="btn sq" onClick={() => setGeneration((g) => g + 1)}>
            {t("terminal.reconnect")}
          </button>
        </div>
      )}
    </div>
  );
}

export function Terminal() {
  const win = useWindow();
  const [tabs, setTabs] = useState<Tab[]>([{ id: 1, status: "connecting", size: "" }]);
  const [active, setActive] = useState(1);
  const nextId = useRef(2);
  const clears = useRef(new Map<number, () => void>());

  const newTab = () => {
    const id = nextId.current++;
    setTabs((all) => [...all, { id, status: "connecting", size: "" }]);
    setActive(id);
  };

  const closeTab = (id: number) => {
    setTabs((all) => {
      if (all.length === 1) return all;
      const i = all.findIndex((tab) => tab.id === id);
      const next = all.filter((tab) => tab.id !== id);
      if (id === active) setActive((next[Math.max(0, i - 1)] ?? next[0])!.id);
      return next;
    });
    clears.current.delete(id);
  };

  useCommands("terminal", {
    run(command) {
      if (command === "newTab") newTab();
      if (command === "closeTab") closeTab(active);
      if (command === "clear") clears.current.get(active)?.();
    },
    state: (command) => (command === "closeTab" ? { disabled: tabs.length === 1 } : {}),
  });

  const current = tabs.find((tab) => tab.id === active);
  const title = `root@lar — ${current?.size || "…"}`;

  return (
    <div className="terminal">
      <Toolbar centered title={title} className="terminal-toolbar">
        <button type="button" className="icon-btn sq toolbar-trailing" aria-label={t("terminal.newTab")} title={t("terminal.newTab")} onClick={newTab}>
          <Plus aria-hidden="true" />
        </button>
      </Toolbar>
      {(tabs.length > 1 || win.mode === "handheld") && (
        <div className="term-tabs" role="tablist">
          {tabs.map((tab, i) => (
            <div key={tab.id} className={`term-tab${tab.id === active ? " is-active" : ""}`}>
              <button type="button" role="tab" aria-selected={tab.id === active} onClick={() => setActive(tab.id)}>
                {t("terminal.tab", { n: i + 1 })}
              </button>
              {tabs.length > 1 && (
                <button type="button" className="term-tab-close" aria-label={t("terminal.closeTab")} onClick={() => closeTab(tab.id)}>
                  <X aria-hidden="true" />
                </button>
              )}
            </div>
          ))}
          {win.mode === "handheld" && (
            <button type="button" className="term-tab-add" aria-label={t("terminal.newTab")} onClick={newTab}>
              <Plus aria-hidden="true" />
            </button>
          )}
        </div>
      )}
      <div className="term-stack">
        {tabs.map((tab) => (
          <Pane
            key={tab.id}
            active={tab.id === active}
            registerClear={(clear) => clears.current.set(tab.id, clear)}
            onStatus={(status, size) =>
              setTabs((all) => all.map((x) => (x.id === tab.id && (x.status !== status || x.size !== size) ? { ...x, status, size } : x)))
            }
          />
        ))}
      </div>
    </div>
  );
}
