import type { AppStatus, ContainerDto } from "@/api/apps";
import type { BadgeTone } from "@/design";
import type { MessageKey } from "@/i18n";

/** Badge colour of an app state: green running, grey stopped, orange half up, red broken. */
export function statusTone(status: AppStatus): BadgeTone {
  switch (status) {
    case "running":
      return "success";
    case "partial":
    case "restarting":
      return "warning";
    case "missing":
      return "danger";
    default:
      return "neutral";
  }
}

export function statusKey(status: AppStatus): MessageKey {
  return `installed.status.${status}`;
}

/** Which of Start/Stop the main button offers: an app with anything running can be stopped. */
export function primaryAction(status: AppStatus): "start" | "stop" | null {
  if (status === "running" || status === "partial" || status === "restarting") return "stop";
  if (status === "stopped") return "start";
  return null;
}

/** Published host ports of a container, as `8080 → 80/tcp`. */
export function portLabel(container: ContainerDto): string {
  return container.ports.map((p) => `${p.hostPort} → ${p.containerPort}/${p.protocol}`).join(", ");
}
