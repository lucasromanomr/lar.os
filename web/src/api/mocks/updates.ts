// Mock of the self-updater, including the outage while the service restarts.
import type { UpdateProgressDto } from "../generated/UpdateProgressDto";
import type { UpdateStatusDto } from "../generated/UpdateStatusDto";
import type { UpdateStepDto } from "../generated/UpdateStepDto";
import type { UpdateStepNameDto } from "../generated/UpdateStepNameDto";
import { getMockSettings } from "./settings";
import { failure, json, type MockRoute } from "./respond";

const NOTES = "## What's new\n\n- **Software update** in Settings.\n- Faster file search.\n\nFixes for the Dock on iPad.";
const BASE = "/api/v1/updates";
const STORAGE_KEY = "lar.mock.update";
const INITIAL_VERSION = "0.1.0";
const STEPS: readonly UpdateStepNameDto[] = ["download", "verify", "install", "restart", "health", "rollback"];
const VERIFY = 4000;
const INSTALL = 5500;
const RESTART = 7000;
const DOWN = 8500;
const HEALTH = 11_500;
const RESULT = 14_000;
const RESTORED = 17_000;

type Attempt = { at: number; from: string; to: string; rollback: boolean };

let checkedAt: string | null = null;
let attempt: Attempt | null = loadAttempt();

function loadAttempt(): Attempt | null {
  const raw = globalThis.sessionStorage?.getItem(STORAGE_KEY);
  return raw ? JSON.parse(raw) as Attempt : null;
}

function timeline(fail: boolean): [number, string][] {
  const common: [number, string][] = [
    [0, "Downloading the release archive"],
    [1000, "Downloaded 25%"],
    [2000, "Downloaded 50%"],
    [3000, "Downloaded 75%"],
    [VERIFY, "Download complete; verifying SHA-256 checksum"],
    [INSTALL, "Checksum verified; replacing the program and web files"],
    [RESTART, "Starting LarOS"],
    [HEALTH, "Checking /api/health (up to 60 s)"],
    [HEALTH + 1000, "Waiting for /api/health (1 s elapsed)"],
  ];
  return fail
    ? [...common, [RESULT, "The new release failed during health"], [RESULT, "Rolling back to the previous release"], [RESTORED, "Previous release is healthy"]]
    : [...common, [RESULT, "The new release is healthy"]];
}

function stepIndex(elapsed: number): number {
  return [VERIFY, INSTALL, RESTART, HEALTH, RESULT].filter((at) => elapsed >= at).length;
}

function progress(install: Attempt, elapsed: number): UpdateProgressDto {
  const rollback = install.rollback && elapsed >= RESULT;
  const currentStep = Math.min(stepIndex(elapsed), rollback ? 5 : 4);
  const finished = rollback ? RESTORED : RESULT;
  const outcome = elapsed < finished ? "running" : rollback ? "rolled_back" : "succeeded";
  const steps = STEPS.slice(0, rollback ? 6 : 5).map((name, index): UpdateStepDto => {
    const stepStatus = rollback && name === "health" ? "failed" : index > currentStep ? "pending"
      : index < currentStep || outcome !== "running" ? "done" : "running";
    return { name, status: stepStatus };
  });
  return {
    startedAt: new Date(install.at).toISOString(),
    from: install.from,
    to: install.to,
    currentVersion: elapsed >= HEALTH && outcome !== "rolled_back" ? install.to : install.from,
    steps,
    downloadPercent: Math.min(100, Math.floor(elapsed / VERIFY * 100)),
    outcome,
    finishedAt: outcome === "running" ? null : new Date(install.at + finished).toISOString(),
    lines: timeline(install.rollback).filter(([at]) => at <= elapsed).map(([at, text], index) => ({
      seq: index + 1, at: new Date(install.at + at).toISOString(), text,
      level: text.includes("failed") ? "error" : "info",
    })),
  };
}

function status(current: UpdateProgressDto | null): UpdateStatusDto {
  const settings = getMockSettings();
  const beta = settings.updateChannel === "beta";
  const latest = checkedAt
    ? { version: beta ? "0.3.0-beta.1" : "0.2.0", publishedAt: "2026-12-01T10:00:00Z", notesUrl: "https://github.com/", notes: NOTES }
    : null;
  const running = current?.outcome === "running";
  const downloading = running && current.steps[0]?.status === "running";
  const currentVersion = current?.currentVersion ?? INITIAL_VERSION;
  return {
    enabled: true,
    currentVersion,
    channel: settings.updateChannel,
    latest,
    updateAvailable: latest !== null && currentVersion < latest.version,
    autoInstall: settings.autoInstallUpdates,
    lastCheckedAt: checkedAt,
    state: downloading ? "downloading" : running ? "installing" : "idle",
    progress: downloading ? current.downloadPercent / 100 : null,
    errorCode: null, retryAt: null,
  };
}

/** Simulates success by default, or recovery when the page URL has `?update=rollback`. */
export const updatesMock: MockRoute = (method, url) => {
  if (!url.pathname.startsWith(BASE)) return undefined;
  const elapsed = attempt ? Math.max(0, Date.now() - attempt.at) : 0;
  if (attempt && elapsed >= DOWN && elapsed < HEALTH) return failure(503, "unavailable", "LarOS is restarting");
  const current = attempt ? progress(attempt, elapsed) : null;
  if (url.pathname === BASE && method === "GET") return json(200, status(current));
  if (url.pathname === `${BASE}/progress` && method === "GET") return json(200, current);
  if (url.pathname === `${BASE}/check` && method === "POST") {
    if (current?.outcome === "running") return failure(409, "update_in_progress", "An update is already being installed");
    checkedAt = new Date().toISOString();
    return json(200, status(current));
  }
  if (url.pathname === `${BASE}/install` && method === "POST") {
    if (current?.outcome === "running") return failure(409, "update_in_progress", "An update is already being installed");
    const { latest, updateAvailable, currentVersion } = status(current);
    if (!latest || !updateAvailable) return failure(409, "update_not_available", "No newer version");
    const rollback = new URLSearchParams(globalThis.location?.search).get("update") === "rollback";
    attempt = { at: Date.now(), from: currentVersion, to: latest.version, rollback };
    globalThis.sessionStorage?.setItem(STORAGE_KEY, JSON.stringify(attempt));
    return json(202, status(progress(attempt, 0)));
  }
  return undefined;
};

/** Test seam: back to never checked. */
export function resetUpdatesMock(): void {
  checkedAt = null;
  attempt = null;
  globalThis.sessionStorage?.removeItem(STORAGE_KEY);
}
