// Loads the CodeMirror support for one language on demand, so a file only downloads the
// grammar it needs. Part of the editor's lazy chunk.
import { StreamLanguage, type LanguageSupport } from "@codemirror/language";
import type { Extension } from "@codemirror/state";
import type { EditorLanguage } from "../../lib/editorLanguage";

const legacy = (parser: Parameters<typeof StreamLanguage.define>[0]): Extension => StreamLanguage.define(parser);

const LOADERS: Record<EditorLanguage, () => Promise<Extension | LanguageSupport>> = {
  javascript: () => import("@codemirror/lang-javascript").then((m) => m.javascript({ jsx: true })),
  typescript: () => import("@codemirror/lang-javascript").then((m) => m.javascript({ jsx: true, typescript: true })),
  json: () => import("@codemirror/lang-json").then((m) => m.json()),
  markdown: () => import("@codemirror/lang-markdown").then((m) => m.markdown()),
  python: () => import("@codemirror/lang-python").then((m) => m.python()),
  rust: () => import("@codemirror/lang-rust").then((m) => m.rust()),
  yaml: () => import("@codemirror/lang-yaml").then((m) => m.yaml()),
  css: () => import("@codemirror/lang-css").then((m) => m.css()),
  html: () => import("@codemirror/lang-html").then((m) => m.html()),
  xml: () => import("@codemirror/lang-xml").then((m) => m.xml()),
  sql: () => import("@codemirror/lang-sql").then((m) => m.sql()),
  shell: () => import("@codemirror/legacy-modes/mode/shell").then((m) => legacy(m.shell)),
  toml: () => import("@codemirror/legacy-modes/mode/toml").then((m) => legacy(m.toml)),
  dockerfile: () => import("@codemirror/legacy-modes/mode/dockerfile").then((m) => legacy(m.dockerFile)),
  ini: () => import("@codemirror/legacy-modes/mode/properties").then((m) => legacy(m.properties)),
  nginx: () => import("@codemirror/legacy-modes/mode/nginx").then((m) => legacy(m.nginx)),
};

/** The highlighting for `language`, or nothing for plain text or when loading fails. */
export async function loadLanguage(language: EditorLanguage | null): Promise<Extension> {
  if (!language) return [];
  try {
    return await LOADERS[language]();
  } catch {
    return []; // shortcut: a grammar that fails to load leaves the text plain but editable.
  }
}
