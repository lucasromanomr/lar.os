// CSI parameters/intermediates and OSC strings (including terminal hyperlinks).
// oxlint-disable-next-line no-control-regex
const ANSI = /(?:\x1b\[|\x9b)[\x20-\x3f]*[\x40-\x7e]?|(?:\x1b\]|\x9d)[^\x07\x1b\x9c]*(?:\x07|\x1b\\|\x9c)?|\x1b/g;

/** Removes terminal control sequences from a captured output line. */
export function stripAnsi(text: string): string {
  return text.replace(ANSI, "");
}
