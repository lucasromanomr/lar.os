import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import { type RefObject, useEffect, useRef, useState } from "react";
import { useAppearance, useMediaQuery } from "@/design";
import { parseExit, resizeMessage, terminalUrl } from "./protocol";
import { xtermTheme } from "./xtermTheme";

export type SessionState = { kind: "connecting" } | { kind: "open" } | { kind: "exited"; code: number | null } | { kind: "failed" };

/**
 * Mounts xterm.js in `host` and connects it to a shell on the server for the component's
 * lifetime (remount to start a new session). Keyboard input goes out as binary frames, output
 * comes back the same way. The colours follow the theme without restarting the shell.
 */
export function useTerminalSession(host: RefObject<HTMLDivElement | null>): SessionState {
  const [state, setState] = useState<SessionState>({ kind: "connecting" });
  const systemDark = useMediaQuery("(prefers-color-scheme: dark)");
  const [{ theme }] = useAppearance();
  const dark = theme === "auto" ? systemDark : theme === "dark";
  const term = useRef<Terminal | null>(null);
  const darkRef = useRef(dark);

  useEffect(() => {
    darkRef.current = dark;
    if (term.current) term.current.options.theme = xtermTheme(dark);
  }, [dark]);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const xterm = new Terminal({ fontFamily: "ui-monospace, 'SF Mono', Menlo, monospace", fontSize: 13, cursorBlink: true, theme: xtermTheme(darkRef.current) });
    term.current = xterm;
    const fit = new FitAddon();
    xterm.loadAddon(fit);
    xterm.open(el);
    fit.fit();
    const socket = new WebSocket(terminalUrl(location, xterm.cols, xterm.rows));
    socket.binaryType = "arraybuffer";
    const encoder = new TextEncoder();
    let exited = false;

    socket.onopen = () => {
      setState({ kind: "open" });
      xterm.focus();
    };
    socket.onmessage = (event: MessageEvent<ArrayBuffer | string>) => {
      if (typeof event.data !== "string") return xterm.write(new Uint8Array(event.data));
      const code = parseExit(event.data);
      if (code !== undefined) {
        exited = true;
        setState({ kind: "exited", code });
      }
    };
    socket.onclose = () => !exited && setState((s) => (s.kind === "open" ? { kind: "exited", code: null } : { kind: "failed" }));
    const input = xterm.onData((data) => socket.readyState === WebSocket.OPEN && socket.send(encoder.encode(data)));
    const resize = xterm.onResize(({ cols, rows }) => socket.readyState === WebSocket.OPEN && socket.send(resizeMessage(cols, rows)));
    const observer = new ResizeObserver(() => fit.fit());
    observer.observe(el);

    return () => {
      observer.disconnect();
      input.dispose();
      resize.dispose();
      // Detach the handlers first: the close event arrives later and would otherwise change the
      // state of the session that replaced this one (StrictMode runs setup, cleanup, setup).
      socket.onopen = null;
      socket.onmessage = null;
      socket.onclose = null;
      socket.close();
      xterm.dispose();
      term.current = null;
    };
  }, [host]);

  return state;
}
