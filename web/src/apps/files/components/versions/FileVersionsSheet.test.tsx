// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import type { FileEntry } from "@/api/files";
import { failure, json } from "@/api/mocks/respond";
import { t } from "@/i18n";
import * as navigation from "../../openFilesAt";
import { FileVersionsSheet } from "./FileVersionsSheet";

const entry: FileEntry = { name: "tax + fee.txt", path: "Docs/tax + fee.txt", kind: "file", sizeBytes: 1024, modified: "2026-12-10T00:00:00Z" };
const plans = [
  { id: 1, settings: { name: "All", profile: "full", folders: [] } },
  { id: 2, settings: { name: "Work", folders: ["Docs"] } },
];
const overview = { available: true, busy: false, plans };
const version = { snapshot: "abcdef00", sizeBytes: 42, time: "2026-12-01T12:00:00Z" };
const listUrl = "/api/v1/backups/plans/2/versions?path=Docs%2Ftax%20%2B%20fee.txt";

afterEach(() => {
  vi.restoreAllMocks();
  setTransport(() => Promise.reject(new Error("unmocked request")));
});

describe("FileVersionsSheet", () => {
  it("prefers the matching plan and reveals only the returned copy", async () => {
    const open = vi.spyOn(navigation, "openFilesAt").mockImplementation(() => {});
    const close = vi.fn();
    const copy = "Restored abcdef00 test/tax + fee.txt";
    const requests: [string, unknown][] = [];
    setTransport(async (url, init) => {
      requests.push([url, init?.body]);
      if (url === "/api/v1/backups") return json(200, overview);
      if (url === listUrl) return json(200, [version]);
      return json(200, copy);
    });
    render(<FileVersionsSheet entry={entry} onClose={close} />);
    fireEvent.click(await screen.findByRole("button", { name: /Restore a copy from/ }));
    fireEvent.click(await screen.findByRole("button", { name: t("files.versions.show") }));
    expect(requests.at(-1)).toEqual(["/api/v1/backups/plans/2/snapshots/abcdef00/file", JSON.stringify({ path: entry.path })]);
    expect(close).toHaveBeenCalled();
    expect(open).toHaveBeenCalledWith("Restored abcdef00 test", copy);
  });

  it("changes plans, explains a pruned version and reloads its list", async () => {
    let removed = false;
    setTransport(async (url, init) => {
      if (url === "/api/v1/backups") return json(200, overview);
      if (init?.method === "POST") {
        removed = true;
        return failure(404, "not_found", "internal text");
      }
      return json(200, url === listUrl || removed ? [] : [version]);
    });
    render(<FileVersionsSheet entry={entry} onClose={vi.fn()} />);
    expect(await screen.findByText(t("files.versions.none"))).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t("files.versions.plan")), { target: { value: "1" } });
    fireEvent.click(await screen.findByRole("button", { name: /Restore a copy from/ }));
    expect(await screen.findByText(t("files.versions.gone"))).toBeTruthy();
    fireEvent.click(screen.getByText(t("common.retry")));
    expect(await screen.findByText(t("files.versions.none"))).toBeTruthy();
    expect(screen.queryByText("internal text")).toBeNull();
  });

  it.each([
    [{ available: false }, "settings.backups.engineTitle"],
    [{ plans: [] }, "files.versions.noPlans"],
    [{ busy: true }, "errors.backupAlreadyRunning"],
  ] as const)("explains unavailable history for %o", async (state, key) => {
    setTransport(async () => json(200, { ...overview, ...state }));
    render(<FileVersionsSheet entry={entry} onClose={vi.fn()} />);
    expect(await screen.findByText(t(key))).toBeTruthy();
    expect(screen.queryByText(t("files.versions.restore"))).toBeNull();
  });
});
