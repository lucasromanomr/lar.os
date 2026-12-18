import type { AppSettingsDto } from "@/api/appJobs";
import type { OpenableApp } from "@/lib/serverUrl/appOpenUrl";
import { appAddress } from "@/lib/serverUrl/serverAddresses";
import { sameTarget } from "./serviceSettings";

type Publishing = Pick<AppSettingsDto, "network" | "filePorts" | "ports" | "fileServices">;

/** Follow the declared web port only. Other published ports can be databases or non-HTTP services. */
export function webPortFor(port: number | null, settings: Publishing): number | null {
  if (port === null) return null;
  const matches = settings.filePorts.filter((p) => p.protocol === "tcp" && p.hostPort === port);
  if (matches.length > 1) return null;
  const target = matches[0];
  if (!target) return port;
  const host = settings.network === "host" || settings.fileServices?.some((s) => s.service === target.service && s.network === "host");
  if (host) return port === target.containerPort ? port : null;
  return settings.ports.find((p) => sameTarget(p, target))?.hostPort ?? port;
}

/** Resolve like Open, keeping credentials, query data and fragments out of the settings sheet. */
export function webAccessUrl(app: OpenableApp, settings: Publishing): string | null {
  const webPort = webPortFor(app.webPort, settings);
  if (!webPort || !Number.isInteger(webPort) || webPort < 1 || webPort > 65535) return null;
  const raw = appAddress({ ...app, webPort });
  if (!raw || app.webPath.startsWith("//") || /[\\\s?#@]/.test(raw)) return null;
  try {
    const url = new URL(raw);
    if ((url.protocol !== "http:" && url.protocol !== "https:") || url.username || url.password) return null;
    return url.href;
  } catch {
    return null;
  }
}
