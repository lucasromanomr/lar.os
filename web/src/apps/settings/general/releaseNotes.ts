// Release notes are Markdown. Shown as plain blocks (headings, list items, paragraphs) with the
// inline marks taken out, so no Markdown library or raw HTML is needed.

/** One block of the notes, ready to show as text. */
export type NoteBlock = {
  kind: "heading" | "item" | "paragraph";
  text: string;
  /** Position in the notes, a stable list key since the notes never change while shown. */
  id: number;
};

/** `**bold**`, `_x_`, `` `code` `` and `[text](url)` become their plain text. */
export function plainInline(text: string): string {
  return text
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/(\*\*|__)(.+?)\1/g, "$2")
    // Single marks only around words, so `snake_case_name` keeps its underscores.
    .replace(/(^|\W)(\*|_)(\S(?:.*?\S)?)\2(?=\W|$)/g, "$1$3")
    .replace(/`([^`]*)`/g, "$1")
    .trim();
}

/** Splits Markdown into blocks: `#` lines are headings, `-`/`*`/`1.` lines items, the rest paragraphs. */
export function parseNotes(markdown: string): NoteBlock[] {
  const blocks: Omit<NoteBlock, "id">[] = [];
  let paragraph: string[] = [];
  const flush = () => {
    if (paragraph.length) blocks.push({ kind: "paragraph", text: plainInline(paragraph.join(" ")) });
    paragraph = [];
  };
  for (const raw of markdown.replace(/\r\n?/g, "\n").split("\n")) {
    const line = raw.trim();
    const heading = /^#{1,6}\s+(.*)$/.exec(line);
    const item = /^(?:[-*+]|\d+[.)])\s+(.*)$/.exec(line);
    if (!line || /^(?:-{3,}|\*{3,}|```.*)$/.test(line)) {
      flush();
    } else if (heading) {
      flush();
      blocks.push({ kind: "heading", text: plainInline(heading[1] ?? "") });
    } else if (item) {
      flush();
      blocks.push({ kind: "item", text: plainInline(item[1] ?? "") });
    } else {
      paragraph.push(line);
    }
  }
  flush();
  return blocks.filter((b) => b.text !== "").map((b, id) => ({ ...b, id }));
}
