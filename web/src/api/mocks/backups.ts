// Mock of `/api/v1/backups`: one daily plan on an external disk with a finished run and a few copies.
import type { BackupReplicaDto } from "../generated/BackupReplicaDto";
import type { EnableReplicaDto } from "../generated/EnableReplicaDto";
import type { BackupsDto } from "../generated/BackupsDto";
import type { NewPlanDto } from "../generated/NewPlanDto";
import type { PlanDto } from "../generated/PlanDto";
import type { PlanSettingsDto } from "../generated/PlanSettingsDto";
import type { RestoreInputDto } from "../generated/RestoreInputDto";
import type { SnapshotDto } from "../generated/SnapshotDto";
import { failure, json, type MockRoute, noContent } from "./respond";

const MiB = 1024 ** 2;
const day = (n: number) => new Date(Date.UTC(2026, 11, 11 - n, 3, 0)).toISOString();

const settings: PlanSettingsDto = {
  profile: "legacy", name: "Diário", system: true, allApps: true, apps: [], folders: ["Documents"], stopApps: true,
  retention: { last: 3, daily: 7, weekly: 4, monthly: 6 },
  schedule: { enabled: true, repeat: "daily", time: "03:00" }, restoreTest: true,
};

const state: BackupsDto = {
  available: true,
  busy: false,
  restore: null,
  testingPlanId: null,
  plans: [{
    id: 1, folder: "Volumes/Backup Disk/LarOS", settings, createdAt: day(30), nextRun: day(-1),
    lastTest: { at: day(4), passed: true, code: null, restored: { kind: "system", name: "" }, stale: [] },
    lastRun: {
      id: 9, startedAt: day(0), finishedAt: day(0), state: "done", addedBytes: 182 * MiB,
      items: [
        { subject: { kind: "system", name: "" }, ok: true, code: null, snapshot: "aa11bb22", addedBytes: 3 * MiB, skipped: [] },
        { subject: { kind: "app", name: "jellyfin" }, ok: true, code: null, snapshot: "bb22cc33", addedBytes: 150 * MiB, skipped: ["/DATA/Media"] },
        { subject: { kind: "app", name: "home-assistant" }, ok: true, code: null, snapshot: "cc33dd44", addedBytes: 29 * MiB, skipped: [] },
        { subject: { kind: "folder", name: "Documents" }, ok: true, code: null, snapshot: "dd44ee55", addedBytes: 0, skipped: [] },
      ],
    },
  }],
};

const snapshots: SnapshotDto[] = [0, 1, 2].flatMap((n) => [
  { id: `aa11bb2${n}`, subject: { kind: "system", name: "" }, time: day(n), paths: ["/var/lib/lar"], sizeBytes: 40 * MiB },
  { id: `aa55bb6${n}`, subject: { kind: "app", name: "laros--memos" }, time: day(n), paths: ["/DATA/AppData/laros--memos/data"], sizeBytes: 2 * MiB },
  { id: `bb22cc3${n}`, subject: { kind: "app", name: "jellyfin" }, time: day(n), paths: ["/DATA/AppData/jellyfin"], sizeBytes: 2100 * MiB },
]);

const replicas = new Map<number, BackupReplicaDto>();
const PLAN = /^\/api\/v1\/backups\/plans\/(\d+)(\/run|\/test|\/runs|\/snapshots|\/snapshots\/([0-9a-f]+)\/restore)?$/;

function create(body: NewPlanDto): Response {
  if (state.plans.some((p) => p.folder === body.folder)) {
    return failure(409, "backup_folder_in_use", "another plan already writes there");
  }
  const plan: PlanDto = { id: state.plans.length + 1, folder: body.folder, settings: body.settings, createdAt: new Date().toISOString(), lastRun: null, nextRun: null, lastTest: null };
  state.plans.push(plan);
  return json(201, { plan, opened: false });
}

/** Answers backups requests. */
export const backupsMock: MockRoute = (method, url, body) => {
  if (url.pathname === "/api/v1/backups" && method === "GET") return json(200, state);
  if (url.pathname === "/api/v1/backups/plans" && method === "POST") return create(body as NewPlanDto);
  if (method === "POST" && url.pathname === "/api/v1/backups/recovery/snapshots") return json(200, snapshots);
  const trial = /^\/api\/v1\/backups\/plans\/(\d+)\/snapshots\/([0-9a-f]+)\/test-app$/.exec(url.pathname);
  if (method === "POST" && trial && state.plans.some((p) => p.id === Number(trial[1]))) {
    const found = snapshots.find((s) => s.id === trial[2]);
    return found?.subject.name === "laros--memos" ? noContent() : failure(400, "backup_trial_unsupported", "Unsupported copy");
  }
  const recovery = /^\/api\/v1\/backups\/recovery\/snapshots\/([0-9a-f]+)\/restore$/.exec(url.pathname);
  const copy = recovery && snapshots.find((snapshot) => snapshot.id === recovery[1]);
  if (method === "POST" && copy) {
    const systemCopy = copy.subject.kind === "system";
    state.restore = {
      planId: null, snapshot: copy.id, subject: copy.subject, startedAt: new Date().toISOString(), state: "done", code: null,
      folder: systemCopy ? null : "Restored/jellyfin 2026-12-11 03.00",
      settingsFile: systemCopy ? "/var/lib/lar/cache/recovery/.example/settings.db" : null,
    };
    return json(202, state.restore);
  }
  const replica = /^\/api\/v1\/backups\/plans\/(\d+)\/replica$/.exec(url.pathname);
  if (replica) {
    const id = Number(replica[1]);
    if (method === "GET") return json(200, replicas.get(id) ?? null);
    if (method === "DELETE") replicas.delete(id);
    if (method === "PUT") {
      replicas.set(id, { ...body as EnableReplicaDto, driveName: "Drive", folder: "LarOS Backups/replica-example",
        pending: 0, sent: 0, missed: 0, sending: false, retryAt: null, lastSent: null });
    }
    return noContent();
  }
  const match = PLAN.exec(url.pathname);
  const plan = match && state.plans.find((p) => p.id === Number(match[1]));
  if (!match || !plan) return undefined;
  const [, , tail, snapshot] = match;
  if (!tail && method === "PUT") { plan.settings = body as PlanSettingsDto; return noContent(); }
  if (!tail && method === "DELETE") { state.plans = state.plans.filter((p) => p !== plan); return noContent(); }
  if (tail === "/test" && method === "POST") {
    plan.lastTest = { at: new Date().toISOString(), passed: true, code: null, restored: { kind: "system", name: "" }, stale: [] };
    return new Response(null, { status: 202 });
  }
  if (tail === "/runs") return json(200, plan.lastRun ? [plan.lastRun] : []);
  if (tail === "/snapshots") return json(200, snapshots);
  if (tail === "/run" && method === "POST") return json(202, { id: 10, startedAt: new Date().toISOString(), finishedAt: null, state: "running", addedBytes: 0, items: [] });
  const found = snapshots.find((s) => s.id === snapshot);
  if (!found || method !== "POST") return undefined;
  const to = (body as RestoreInputDto).to;
  state.restore = {
    planId: plan.id, snapshot: found.id, subject: found.subject, startedAt: new Date().toISOString(), state: "done", code: null,
    folder: to === "folder" ? "Restored/LarOS 2026-12-11 03.00" : null,
    settingsFile: null,
  };
  return json(202, state.restore);
};
