// Where a custom app comes from (a Compose file, a link, a `docker run` command or a short
// form) and how each turns into the body of `POST /api/v1/apps/custom/convert`.
import type { AppFormDto, ConvertRequest } from "@/api/appJobs";
import { parsePort } from "@/lib/parsePort";

export type SourceKind = ConvertRequest["kind"];

export const SOURCE_KINDS: readonly SourceKind[] = ["compose", "url", "dockerRun", "form"];

/** The form as typed: lists are one entry per line. */
export type FormDraft = {
  image: string;
  name: string;
  /** `8080:80` or `53:53/udp`, one per line. */
  ports: string;
  /** `/host/path:/container/path` with an optional `:ro`, one per line. */
  volumes: string;
  /** `KEY=value`, one per line. */
  env: string;
  restart: "" | "no" | "always" | "unless-stopped" | "on-failure";
  memoryMib: string;
};

export type SourceDraft = { compose: string; url: string; command: string; form: FormDraft };

export const EMPTY_SOURCE: SourceDraft = {
  compose: "",
  url: "",
  command: "",
  form: { image: "", name: "", ports: "", volumes: "", env: "", restart: "unless-stopped", memoryMib: "" },
};

export type SourceError =
  | "installed.custom.error.compose"
  | "installed.custom.error.url"
  | "installed.custom.error.command"
  | "installed.custom.error.image"
  | "installed.custom.error.ports"
  | "installed.custom.error.volumes"
  | "installed.custom.error.env"
  | "installed.custom.error.memory";

const lines = (text: string) => text.split("\n").map((l) => l.trim()).filter((l) => l !== "");

/** `8080:80/udp` → a port pair; `null` when malformed. */
export function parsePortLine(line: string): AppFormDto["ports"][number] | null {
  const match = /^(\d+):(\d+)(\/(tcp|udp))?$/.exec(line);
  const host = parsePort(match?.[1] ?? "");
  const container = parsePort(match?.[2] ?? "");
  if (host === null || container === null) return null;
  return { host, container, udp: match?.[4] === "udp" };
}

/** `/srv/a:/a:ro` → a mount; `null` when malformed. */
export function parseVolumeLine(line: string): AppFormDto["volumes"][number] | null {
  const [host = "", container = "", mode, ...rest] = line.split(":");
  if (host === "" || !container.startsWith("/") || rest.length > 0) return null;
  if (mode !== undefined && mode !== "ro" && mode !== "rw") return null;
  return { host, container, readOnly: mode === "ro" };
}

/** `KEY=value` → a variable; `null` without a name. */
export function parseEnvLine(line: string): AppFormDto["env"][number] | null {
  const at = line.indexOf("=");
  const name = at < 0 ? line : line.slice(0, at);
  if (!/^[A-Za-z_][A-Za-z0-9_.-]*$/.test(name)) return null;
  return { name, value: at < 0 ? "" : line.slice(at + 1) };
}

/** Every entry of a list, or `null` if any line is wrong. */
function all<T>(text: string, parse: (line: string) => T | null): T[] | null {
  const parsed = lines(text).map(parse);
  return parsed.every((p) => p !== null) ? (parsed as T[]) : null;
}

/** The form as a request body, or the first problem. */
export function formRequest(form: FormDraft): AppFormDto | SourceError {
  if (!/^\S+$/.test(form.image.trim())) return "installed.custom.error.image";
  const ports = all(form.ports, parsePortLine);
  if (ports === null) return "installed.custom.error.ports";
  const volumes = all(form.volumes, parseVolumeLine);
  if (volumes === null) return "installed.custom.error.volumes";
  const env = all(form.env, parseEnvLine);
  if (env === null) return "installed.custom.error.env";
  const memory = form.memoryMib.trim();
  if (memory !== "" && !(/^\d{1,6}$/.test(memory) && Number(memory) >= 6)) return "installed.custom.error.memory";
  return {
    image: form.image.trim(),
    ...(form.name.trim() === "" ? {} : { name: form.name.trim() }),
    ports,
    volumes,
    env,
    ...(form.restart === "" ? {} : { restart: form.restart }),
    ...(memory === "" ? {} : { memoryMib: Number(memory) }),
  };
}

/** The convert request for the chosen source, or the problem to show. */
export function convertRequest(kind: SourceKind, draft: SourceDraft): ConvertRequest | SourceError {
  switch (kind) {
    case "compose":
      return /^\s*services\s*:/m.test(draft.compose) ? { kind, compose: draft.compose } : "installed.custom.error.compose";
    case "url":
      return /^https:\/\/\S+$/.test(draft.url.trim()) ? { kind, url: draft.url.trim() } : "installed.custom.error.url";
    case "dockerRun":
      return /^\s*(sudo\s+)?(docker|podman)\s+(container\s+)?run\s/.test(draft.command)
        ? { kind, command: draft.command }
        : "installed.custom.error.command";
    case "form": {
      const form = formRequest(draft.form);
      return typeof form === "string" ? form : { kind, form };
    }
  }
}
