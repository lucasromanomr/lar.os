// The catalog's install notes: pick the user's language and split out the `code` spans the catalog marks
// with backticks, so the text renders as plain text with inline code and never as HTML.
import type { LocalizedTextDto } from "@/api/appJobs";
import type { Locale } from "@/i18n";

/** A run of the notes: plain text, or a value to copy (between backticks in the catalog); `at` is where it starts. */
export type NotePart = { code: boolean; text: string; at: number };

/** The text in `locale`, falling back to English; empty when there is none. */
export function pickText(text: LocalizedTextDto | null | undefined, locale: Locale): string {
  if (!text) return "";
  return locale === "pt-BR" && text.ptBr ? text.ptBr : text.en;
}

/** Plain and code runs in order; an unmatched backtick stays as typed. */
export function noteParts(text: string): NotePart[] {
  const pieces = text.split("`");
  // An even count of pieces means the last backtick has no partner: glue it back as plain text.
  const unmatched = pieces.length % 2 === 0 ? `\`${pieces.pop() ?? ""}` : "";
  let at = 0;
  const parts = pieces.map((piece, i) => {
    const part = { code: i % 2 === 1, text: piece, at };
    at += piece.length + 1;
    return part;
  });
  if (unmatched) parts.push({ code: false, text: unmatched, at: at - 1 });
  return parts.filter((p) => p.text !== "");
}

/** The notes as plain text for the clipboard: the backticks go, the values stay. */
export function plainNotes(text: string): string {
  return noteParts(text)
    .map((p) => p.text)
    .join("");
}
