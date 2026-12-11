// Gathers the support report's parts from the APIs that already exist; a part that fails is
// left out (marked in the report) instead of failing the whole report.
import { appsApi } from "@/api/apps";
import { api } from "@/api/client";
import { journalApi } from "@/api/journal";
import { updatesApi } from "@/api/updates";
import type { ReportParts } from "./diagnosticsReport";

const settled = <T,>(promise: Promise<T>): Promise<T | null> => promise.then((v) => v, () => null);

/** Every part of the report, read in parallel. */
export async function collectReport(now = new Date()): Promise<ReportParts> {
  const [status, summary, metrics, overview, larLog, kernelLog] = await Promise.all([
    settled(updatesApi.status()),
    settled(api.summary()),
    settled(api.metrics()),
    settled(appsApi.overview()),
    settled(journalApi.read("lar", 500)),
    settled(journalApi.read("kernel", 200)),
  ]);
  return { generatedAt: now, version: status?.currentVersion ?? null, summary, metrics, apps: overview?.apps ?? null, larLog, kernelLog };
}
