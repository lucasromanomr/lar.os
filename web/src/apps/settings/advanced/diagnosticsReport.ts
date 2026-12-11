// The support report: a plain-text snapshot of the server for someone helping with a problem.
// Its contents are technical and stay in English, like the logs they carry.
import type { AppDto } from "@/api/apps";
import type { SystemMetricsDto } from "@/api/generated/SystemMetricsDto";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import type { JournalEntryDto } from "@/api/journal";
import { logFieldsText } from "@/apps/installed/logs/logRows";

/** What the report is made of; `null` marks a part that could not be read. */
export type ReportParts = {
  generatedAt: Date;
  version: string | null;
  summary: SystemSummaryDto | null;
  metrics: SystemMetricsDto | null;
  apps: readonly AppDto[] | null;
  larLog: readonly JournalEntryDto[] | null;
  kernelLog: readonly JournalEntryDto[] | null;
};

const MiB = 1024 ** 2;
const mib = (bytes: number) => `${Math.round(bytes / MiB)} MiB`;

function section(title: string, lines: readonly string[] | null): string {
  return `== ${title} ==\n${lines === null ? "(could not be read)" : lines.length === 0 ? "(none)" : lines.join("\n")}\n`;
}

function systemLines(s: SystemSummaryDto): string[] {
  const days = (s.uptimeSeconds / 86_400).toFixed(1);
  return [`hostname: ${s.hostname}`, `uptime: ${days} days`, `load: ${s.load.join(" ")}`,
    `memory: ${mib(s.memoryUsedBytes)} used of ${mib(s.memoryTotalBytes)}`, `trial mode: ${s.trial ? "on" : "off"}`];
}

function metricLines(m: SystemMetricsDto): string[] {
  return [`cpu: ${m.cpu.totalPercent.toFixed(1)}% over ${m.cpu.perCorePercent.length} cores`,
    `temperature: ${m.temperatureCelsius === null ? "unknown" : `${m.temperatureCelsius.toFixed(1)} °C`}`,
    `swap: ${mib(m.memory.swapUsedBytes)} used of ${mib(m.memory.swapTotalBytes)}`,
    ...m.disks.map((d) => `disk ${d.mountPoint} (${d.device}, ${d.fsType}): ${mib(d.usedBytes)} used of ${mib(d.totalBytes)}`)];
}

function appLines(apps: readonly AppDto[]): string[] {
  return apps.map((a) => `${a.id} ${a.version ?? "-"} ${a.status}: ${a.containers.map((c) => `${c.name}=${c.state}`).join(", ")}`);
}

function logLines(entries: readonly JournalEntryDto[]): string[] {
  return entries.map((e) => {
    const fields = logFieldsText(e.fields);
    return e.at + " " + e.priority + " " + (e.target ?? e.identifier) + ": " + e.message + (fields ? " " + fields : "");
  });
}

/** The report text. Holds no passwords or keys: only states, sizes and the service and kernel logs. */
export function buildReport(p: ReportParts): string {
  return [
    `LarOS support report, ${p.generatedAt.toISOString()}\n`,
    section("LarOS", p.version === null ? null : [`version: ${p.version}`]),
    section("System", p.summary && systemLines(p.summary)),
    section("Resources", p.metrics && metricLines(p.metrics)),
    section("Apps", p.apps && appLines(p.apps)),
    section("LarOS log", p.larLog && logLines(p.larLog)),
    section("Kernel log", p.kernelLog && logLines(p.kernelLog)),
  ].join("\n");
}

/** File name of the report: `laros-report-<host>-<UTC date and time>.txt`. */
export function reportFileName(p: Pick<ReportParts, "generatedAt" | "summary">): string {
  const stamp = p.generatedAt.toISOString().slice(0, 16).replace(/[-:]/g, "").replace("T", "-");
  const host = (p.summary?.hostname ?? "server").replace(/[^A-Za-z0-9-]/g, "");
  return `laros-report-${host}-${stamp}.txt`;
}
