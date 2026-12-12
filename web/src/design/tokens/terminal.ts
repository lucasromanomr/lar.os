import type { ITheme } from "@xterm/xterm";

/** Terminal colours for the current colour scheme, matched to the window's panel. */
export function xtermTheme(dark: boolean): ITheme {
  return dark
    ? { background: "#1c1c20", foreground: "#e8e8ed", cursor: "#2d8cff", selectionBackground: "#2d8cff55",
        black: "#1c1c20", red: "#ff6b62", green: "#5ad97a", yellow: "#ffd95a", blue: "#4aa3ff", magenta: "#c27bff", cyan: "#5ccfff", white: "#e8e8ed",
        brightBlack: "#6e6e73", brightRed: "#ff8a83", brightGreen: "#7fe39a", brightYellow: "#ffe38a", brightBlue: "#7cbcff", brightMagenta: "#d6a3ff", brightCyan: "#8adcff", brightWhite: "#ffffff" }
    : { background: "#f3f4f8", foreground: "#1d1d1f", cursor: "#0a6cf5", selectionBackground: "#0a6cf533",
        black: "#1d1d1f", red: "#c9302c", green: "#1f8538", yellow: "#a87400", blue: "#0a5fd6", magenta: "#8634b8", cyan: "#0b7fb5", white: "#c7c7cc",
        brightBlack: "#6e6e73", brightRed: "#e5332a", brightGreen: "#28a745", brightYellow: "#c99500", brightBlue: "#0a6cf5", brightMagenta: "#9a3fd0", brightCyan: "#0b95d6", brightWhite: "#ffffff" };
}
