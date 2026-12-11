// Which syntax highlighting the text editor uses for a file, by its name. Pure, so the list is
// tested without loading the editor.
import { extension } from "./path";

/** Languages the editor highlights. */
export type EditorLanguage =
  | "javascript" | "typescript" | "json" | "markdown" | "python" | "rust" | "yaml" | "css"
  | "html" | "xml" | "sql" | "shell" | "toml" | "dockerfile" | "ini" | "nginx";

const BY_EXTENSION: Record<string, EditorLanguage> = {
  js: "javascript", mjs: "javascript", cjs: "javascript", jsx: "javascript",
  ts: "typescript", mts: "typescript", cts: "typescript", tsx: "typescript",
  json: "json", jsonc: "json", webmanifest: "json",
  md: "markdown", markdown: "markdown",
  py: "python", rs: "rust", yml: "yaml", yaml: "yaml",
  css: "css", scss: "css", less: "css",
  html: "html", htm: "html", vue: "html", svelte: "html",
  xml: "xml", svg: "xml", plist: "xml",
  sql: "sql", sh: "shell", bash: "shell", zsh: "shell",
  toml: "toml", ini: "ini", conf: "ini", cfg: "ini", env: "ini", properties: "ini", service: "ini",
};

/** Names that say the language without an extension. */
const BY_NAME: Record<string, EditorLanguage> = {
  dockerfile: "dockerfile", containerfile: "dockerfile", "nginx.conf": "nginx",
  ".bashrc": "shell", ".profile": "shell", ".zshrc": "shell", ".env": "ini", "cargo.lock": "toml",
};

/** The language to highlight `name` as, or `null` for plain text. */
export function editorLanguage(name: string): EditorLanguage | null {
  const lower = name.toLowerCase();
  if (BY_NAME[lower]) return BY_NAME[lower];
  if (lower.startsWith("dockerfile.") || lower.endsWith(".dockerfile")) return "dockerfile";
  if (lower.startsWith("docker-compose") || lower.startsWith("compose.")) return "yaml";
  return BY_EXTENSION[extension(lower)] ?? null;
}

/** Name shown in the editor's status bar ("YAML", "Plain text" comes from the catalog). */
export const LANGUAGE_NAMES: Record<EditorLanguage, string> = {
  javascript: "JavaScript", typescript: "TypeScript", json: "JSON", markdown: "Markdown", python: "Python",
  rust: "Rust", yaml: "YAML", css: "CSS", html: "HTML", xml: "XML", sql: "SQL", shell: "Shell",
  toml: "TOML", dockerfile: "Dockerfile", ini: "INI", nginx: "nginx",
};
