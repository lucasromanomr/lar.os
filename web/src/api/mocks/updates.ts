// Mock of `/api/v1/updates`: a check finds 0.2.0, and an install downloads for a few seconds,
// then stays "installing" as the real server does until it restarts.
import type { UpdateStatusDto } from "../generated/UpdateStatusDto";
import { getMockSettings } from "./settings";
import { json, type MockRoute } from "./respond";

const NOTES = "## What's new\n\n- **Software update** in Settings.\n- Faster file search.\n\nFixes for the Dock on iPad.";
const DOWNLOAD_MS = 4000;

let checkedAt: string | null = null;
let installStarted: number | null = null;

function status(): UpdateStatusDto {
  const settings = getMockSettings();
  const beta = settings.updateChannel === "beta";
  const latest = checkedAt
    ? { version: beta ? "0.3.0-beta.1" : "0.2.0", publishedAt: "2026-12-01T10:00:00Z", notesUrl: "https://github.com/", notes: NOTES }
    : null;
  const elapsed = installStarted === null ? null : Date.now() - installStarted;
  const downloading = elapsed !== null && elapsed < DOWNLOAD_MS;
  return {
    enabled: true,
    currentVersion: "0.1.0",
    channel: settings.updateChannel,
    latest,
    updateAvailable: latest !== null,
    autoInstall: settings.autoInstallUpdates,
    lastCheckedAt: checkedAt,
    state: elapsed === null ? "idle" : downloading ? "downloading" : "installing",
    progress: downloading ? elapsed / DOWNLOAD_MS : null,
    errorCode: null,
  };
}

/** Answers the three update routes. */
export const updatesMock: MockRoute = (method, url) => {
  if (url.pathname === "/api/v1/updates" && method === "GET") return json(200, status());
  if (url.pathname === "/api/v1/updates/check" && method === "POST") {
    checkedAt = new Date().toISOString();
    return json(200, status());
  }
  if (url.pathname === "/api/v1/updates/install" && method === "POST") {
    if (installStarted !== null) return json(409, { error: "an update is already being installed", code: "update_in_progress" });
    if (!status().updateAvailable) return json(409, { error: "no newer version", code: "update_not_available" });
    installStarted = Date.now();
    return json(202, status());
  }
  return undefined;
};

/** Test seam: back to never checked. */
export function resetUpdatesMock(): void {
  checkedAt = null;
  installStarted = null;
}
