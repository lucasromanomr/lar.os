// The CodeMirror 6 editor (MIT) as the Files text editor uses it: line numbers, search, undo,
// bracket matching, LarOS colours from the design tokens. Loaded lazily (see TextEditor).
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, foldGutter, HighlightStyle, indentOnInput, syntaxHighlighting } from "@codemirror/language";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import { Compartment, EditorState } from "@codemirror/state";
import {
  drawSelection, EditorView, highlightActiveLine, highlightActiveLineGutter, keymap, lineNumbers,
} from "@codemirror/view";
import { tags } from "@lezer/highlight";
import type { EditorLanguage } from "../../lib/editorLanguage";
import { loadLanguage } from "./languages";

/** What the editor tells its owner. */
export type EditorEvents = { onChange: (text: string) => void; onSave: () => void };

/** A mounted editor. */
export type MountedEditor = {
  text: () => string;
  /** Replaces the whole text (after reloading from the server). */
  setText: (text: string) => void;
  setWrap: (wrap: boolean) => void;
  focus: () => void;
  destroy: () => void;
};

const colours = HighlightStyle.define([
  { tag: [tags.keyword, tags.controlKeyword, tags.moduleKeyword], color: "var(--syntax-keyword)" },
  { tag: [tags.string, tags.special(tags.string)], color: "var(--syntax-string)" },
  { tag: [tags.number, tags.bool, tags.null, tags.atom], color: "var(--syntax-number)" },
  { tag: [tags.comment, tags.lineComment, tags.blockComment], color: "var(--syntax-comment)", fontStyle: "italic" },
  { tag: [tags.function(tags.variableName), tags.function(tags.propertyName)], color: "var(--syntax-function)" },
  { tag: [tags.typeName, tags.className, tags.namespace], color: "var(--syntax-type)" },
  { tag: [tags.propertyName, tags.attributeName], color: "var(--syntax-property)" },
  { tag: [tags.heading], color: "var(--syntax-type)", fontWeight: "bold" },
  { tag: [tags.link, tags.url], color: "var(--syntax-type)", textDecoration: "underline" },
  { tag: [tags.meta, tags.processingInstruction], color: "var(--syntax-comment)" },
  { tag: [tags.tagName], color: "var(--syntax-keyword)" },
]);

const theme = EditorView.theme({
  "&": { height: "100%", color: "var(--label)", backgroundColor: "transparent", fontSize: "var(--text-body)" },
  ".cm-scroller": { fontFamily: "var(--font-mono)", lineHeight: "1.55" },
  ".cm-content": { caretColor: "var(--accent)" },
  ".cm-gutters": { backgroundColor: "transparent", color: "var(--label-3)", border: "none" },
  ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "var(--fill-2)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": { backgroundColor: "var(--accent-soft)" },
  ".cm-searchMatch": { backgroundColor: "color-mix(in srgb, var(--yellow) 30%, transparent)" },
  ".cm-panels": { backgroundColor: "var(--panel)", color: "var(--label)", borderColor: "var(--separator)" },
});

/** Mounts an editor in `parent` with `text`, highlighted as `language` once its grammar loads. */
export function mountEditor(parent: HTMLElement, text: string, language: EditorLanguage | null, events: EditorEvents): MountedEditor {
  const languageSlot = new Compartment();
  const wrapSlot = new Compartment();
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc: text,
      extensions: [
        lineNumbers(), highlightActiveLineGutter(), foldGutter(), history(), drawSelection(), indentOnInput(),
        bracketMatching(), highlightActiveLine(), highlightSelectionMatches(), syntaxHighlighting(colours), theme,
        keymap.of([
          { key: "Mod-s", preventDefault: true, run: () => (events.onSave(), true) },
          ...defaultKeymap, ...historyKeymap, ...searchKeymap, indentWithTab,
        ]),
        EditorView.updateListener.of((update) => update.docChanged && events.onChange(update.state.doc.toString())),
        languageSlot.of([]), wrapSlot.of([]),
      ],
    }),
  });
  void loadLanguage(language).then((support) => view.dispatch({ effects: languageSlot.reconfigure(support) }));
  return {
    text: () => view.state.doc.toString(),
    setText: (next) => view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: next } }),
    setWrap: (wrap) => view.dispatch({ effects: wrapSlot.reconfigure(wrap ? EditorView.lineWrapping : []) }),
    focus: () => view.focus(),
    destroy: () => view.destroy(),
  };
}
