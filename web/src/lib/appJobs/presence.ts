// Pure rules for app presence as icons show it: the badge of each presence, and how live
// `presence` events and `/presence` answers fold into the list of icons.
import type { JobPhaseDto } from "@/api/generated/JobPhaseDto";
import type { AppPresenceDto, PresenceDto, PresenceEventDto } from "@/api/appJobs";
import type { JobKindDto } from "@/api/generated/JobKindDto";
import type { BadgeTone } from "@/design";
import type { MessageKey } from "@/i18n";
import { isFinished, type JobsByApp } from "./jobs";

/** Name of a glyph exported by `@/design/icons`. */
export type PresenceIcon = "Download" | "RefreshCw" | "SlidersHorizontal" | "Trash2" | "CircleCheck" | "Square" | "RotateCw" | "TriangleAlert" | "CircleAlert" | "Info";

/** How an icon's status badge looks: colour, glyph, words, and whether work is under way. */
export type PresenceBadge = {
  tone: BadgeTone;
  icon: PresenceIcon;
  labelKey: MessageKey;
  /** A job or a restart runs: show it moving (a spinner, a pulsing badge). */
  busy: boolean;
};

const BADGES: Record<PresenceDto, Omit<PresenceBadge, "labelKey">> = {
  installing: { tone: "accent", icon: "Download", busy: true },
  updating: { tone: "accent", icon: "RefreshCw", busy: true },
  reconfiguring: { tone: "accent", icon: "SlidersHorizontal", busy: true },
  removing: { tone: "warning", icon: "Trash2", busy: true },
  preparing: { tone: "accent", icon: "RefreshCw", busy: true },
  unavailable: { tone: "warning", icon: "TriangleAlert", busy: false },
  running: { tone: "success", icon: "CircleCheck", busy: false },
  stopped: { tone: "neutral", icon: "Square", busy: false },
  restarting: { tone: "warning", icon: "RotateCw", busy: true },
  partial: { tone: "warning", icon: "TriangleAlert", busy: false },
  error: { tone: "danger", icon: "CircleAlert", busy: false },
  unknown: { tone: "neutral", icon: "Info", busy: false },
};

/** The badge of `presence`. */
export function presenceBadge(presence: PresenceDto): PresenceBadge {
  return { ...BADGES[presence], labelKey: `presence.${presence}` };
}

/** The presence of an app while a job of `kind` runs on it, as the server words it. */
export function jobPresence(kind: JobKindDto, phase?: JobPhaseDto): PresenceDto {
  if (phase === "preparing") return "preparing";
  if (kind === "install") return "installing";
  if (kind === "remove") return "removing";
  if (kind === "reconfigure") return "reconfiguring";
  return "updating";
}

/** Opacity of a ghost icon (an app still being installed); installed icons are fully opaque. */
export const GHOST_OPACITY = 0.45;

/** The list after one live event: the entry replaced or added, or removed when it went. */
export function applyPresenceEvent(apps: readonly AppPresenceDto[], event: PresenceEventDto): AppPresenceDto[] {
  const index = apps.findIndex((a) => a.appId === event.appId);
  if (!event.entry) return apps.filter((a) => a.appId !== event.appId);
  if (index < 0) return [...apps, event.entry];
  return apps.map((a, i) => (i === index ? event.entry ?? a : a));
}

/**
 * Folds a `/presence` answer into what is known. Apps in `touched` got live events while the
 * request was out: they keep what those events said (including having gone).
 */
export function mergePresence(current: readonly AppPresenceDto[], answer: readonly AppPresenceDto[], touched: ReadonlySet<string>): AppPresenceDto[] {
  const order = new Map(answer.map((a, i) => [a.appId, i]));
  const place = (a: AppPresenceDto) => order.get(a.appId) ?? answer.length;
  const fromAnswer = answer.filter((a) => !touched.has(a.appId));
  const live = current.filter((c) => touched.has(c.appId));
  return [...fromAnswer, ...live].sort((a, b) => place(a) - place(b));
}

/** Progress of an entry in percent, 0 to 100, or `null` without a running job. */
export function presencePercent(entry: AppPresenceDto): number | null {
  return entry.progress === null ? null : Math.round(Math.min(1, Math.max(0, entry.progress)) * 100);
}

/** Overlay fresh tickets and jobs before the matching icon events arrive. */
export function activePresence(entries: readonly AppPresenceDto[], jobs: JobsByApp, refreshing: boolean) {
  const live = new Map(entries.map((entry) => [entry.appId, entry]));
  for (const job of jobs.values()) {
    const current = live.get(job.appId);
    if (current && current.jobId !== null && current.jobId > job.id) continue;
    if (isFinished(job.phase)) {
      if (current?.jobId === job.id && (job.phase === "failed" || !refreshing)) live.delete(job.appId);
      continue;
    }
    if (job.phase === "queued" && current?.jobId === job.id) continue;
    live.set(job.appId, {
      appId: job.appId, appName: job.appName, appIcon: job.appIcon,
      presence: jobPresence(job.kind, job.phase), ghost: job.kind === "install", progress: job.progress,
      jobId: job.id, jobKind: job.kind, jobPhase: job.phase,
    });
  }
  return live;
}
