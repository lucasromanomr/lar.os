// Wire protocol of GET /api/v1/terminal/ws (see docs/features/terminal.md): binary frames are
// raw bytes both ways, text frames are JSON control messages.

import type { TerminalClientMessage } from "@/api/generated/TerminalClientMessage";
import type { TerminalServerMessage } from "@/api/generated/TerminalServerMessage";

/** Size limits the server accepts; anything else is clamped before it is sent. */
export const COLS = { min: 10, max: 500 } as const;
export const ROWS = { min: 5, max: 200 } as const;

const clamp = (n: number, { min, max }: { min: number; max: number }) => Math.min(max, Math.max(min, Math.round(n)));

/** WebSocket URL for the current page, using wss when the page is served over https. */
export function terminalUrl(location: Pick<Location, "protocol" | "host">, cols: number, rows: number): string {
  const scheme = location.protocol === "https:" ? "wss:" : "ws:";
  return `${scheme}//${location.host}/api/v1/terminal/ws?cols=${clamp(cols, COLS)}&rows=${clamp(rows, ROWS)}`;
}

export function resizeMessage(cols: number, rows: number): string {
  const message: TerminalClientMessage = { type: "resize", cols: clamp(cols, COLS), rows: clamp(rows, ROWS) };
  return JSON.stringify(message);
}

/** Exit code from a text frame, `null` for a signal, or undefined when the frame is not an exit. */
export function parseExit(text: string): number | null | undefined {
  try {
    const message = JSON.parse(text) as Partial<TerminalServerMessage>;
    return message.type === "exit" ? (message.code ?? null) : undefined;
  } catch {
    return undefined;
  }
}
