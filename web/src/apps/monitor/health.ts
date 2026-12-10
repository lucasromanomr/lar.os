import type { SystemMetrics } from "@/api/contracts";
import type { MessageKey } from "@/i18n";
import { usagePercent } from "@/lib/format";

export type Health = { level: "ok" | "warning" | "critical"; key: MessageKey };

/**
 * The server's state in one plain sentence, from the most to the least urgent problem:
 * a full disk, then heat, memory and CPU. Thresholds: 90 % (85 °C) is critical, 80 % (75 °C) a warning.
 */
export function healthOf(m: SystemMetrics): Health {
  const disk = Math.max(0, ...m.disks.map((d) => usagePercent(d.usedBytes, d.totalBytes)));
  const memory = usagePercent(m.memory.usedBytes, m.memory.totalBytes);
  const temp = m.temperatureCelsius ?? 0;
  const checks: Array<[number, number, number, MessageKey]> = [
    [disk, 80, 90, "monitor.health.disk"],
    [temp, 75, 85, "monitor.health.heat"],
    [memory, 80, 90, "monitor.health.memory"],
    [m.cpu.totalPercent, 80, 95, "monitor.health.cpu"],
  ];
  for (const level of ["critical", "warning"] as const) {
    for (const [value, warn, crit, key] of checks) {
      if (value >= (level === "critical" ? crit : warn)) return { level, key };
    }
  }
  return { level: "ok", key: "monitor.health.ok" };
}
