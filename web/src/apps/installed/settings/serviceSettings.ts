import type { AppSettingsDto, PortOverrideDto } from "@/api/appJobs";
import { locale, t } from "@/i18n";

type Service = AppSettingsDto["fileServices"][number];

/** One published port in the same direction as the container list. */
export function portText(port: PortOverrideDto): string {
  return `${port.hostPort} → ${port.containerPort}/${port.protocol.toUpperCase()}`;
}

/** A port override replaces the publishing rule only for that service, target and transport. */
export function sameTarget(a: PortOverrideDto, b: PortOverrideDto): boolean {
  return a.service === b.service && a.protocol === b.protocol && a.containerPort === b.containerPort;
}

const portList = (ports: PortOverrideDto[]) => ports.map(portText).join(", ") || t("installed.defaults.noPorts");

/** Configured values, not live Docker state. An explicit network mode skips the shared network. */
export function serviceSettings(settings: AppSettingsDto, file: Service) {
  const base = settings.filePorts.filter((p) => p.service === file.service);
  const changes = settings.ports.filter((p) => p.service === file.service);
  const ports = [...base.filter((p) => !changes.some((o) => sameTarget(o, p))), ...changes];
  const shared = settings.network === "shared" && (file.network === "default" || file.network === "custom");
  const host = settings.network === "host" || file.network === "host";
  const unspecified = t("installed.defaults.unspecified");
  return [
    {
      label: t("installed.settings.restart"),
      base: file.restart ? t(`installed.restartPolicy.${file.restart}`) : unspecified,
      override: settings.restart === "file" ? null : t(`installed.restartPolicy.${settings.restart}`),
    },
    {
      label: t("installed.settings.memory"),
      base: file.memory ?? unspecified,
      override: settings.memoryMib === null ? null : t("installed.defaults.mib", { value: settings.memoryMib.toLocaleString(locale) }),
    },
    {
      label: t("installed.settings.network"),
      base: t(`installed.defaults.network.${file.network}`),
      override: settings.network === "host" ? t("installed.network.host") : shared ? t("installed.network.shared") : null,
    },
    {
      label: t("installed.defaults.portDirection"),
      base: file.network === "host" ? t("installed.defaults.hostPorts") : portList(base),
      override: settings.network === "host" ? t("installed.defaults.hostPorts") : !host && changes.length > 0 ? portList(ports) : null,
    },
  ];
}

/** The same host path may be mounted in multiple services, sometimes with different access. */
export function bindAccess(files: Service[], index: number) {
  const entries = files.flatMap((s) => s.binds.filter((b) => b.index === index));
  if (!entries.some((b) => b.readOnly)) return "writable";
  return entries.every((b) => b.readOnly) ? "readOnly" : "mixed";
}
