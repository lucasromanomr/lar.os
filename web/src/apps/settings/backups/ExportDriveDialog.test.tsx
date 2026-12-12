// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { backupsApi } from "@/api/backups";
import { setTransport } from "@/api/client";
import { json } from "@/api/mocks/respond";
import { t } from "@/i18n";
import { ExportDriveDialog } from "./ExportDriveDialog";

afterEach(() => {
  vi.restoreAllMocks();
  setTransport(() => Promise.reject(new Error("no network in tests")));
});

it("downloads from the selected plan without buffering the archive in JS", () => {
  const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
  backupsApi.downloadCopy(2, "abc01234");
  expect(click).toHaveBeenCalledOnce();
  expect(click.mock.contexts[0]).toMatchObject({
    pathname: "/api/v1/backups/plans/2/snapshots/abc01234/download",
    download: "lar-backup-abc01234.tar",
  });
});

const drive = { name: "Personal", provider: "googleDrive", readOnly: false, id: 4, state: "connected" };

it("requires confirmation and sends only to a connected writable account", async () => {
  const requests: string[] = [];
  setTransport(async (url, init) => {
    if (url === "/api/v1/cloud-drives") return json(200, { drives: [
      { ...drive, id: 1, name: "Read-only", readOnly: true },
      { ...drive, id: 2, name: "Offline", state: "notConnected" }, drive,
    ] });
    requests.push(`${init?.method} ${url}`);
    return json(200, "LarOS Backups/copy.tar");
  });
  render(<ExportDriveDialog planId={2} snapshot="abc01234" onClose={() => {}} />);
  expect(await screen.findByText("Personal")).toBeTruthy();
  expect(screen.queryByText("Offline")).toBeNull();
  expect(screen.queryByText("Read-only")).toBeNull();
  expect(requests).toEqual([]);
  fireEvent.click(screen.getByRole("button", { name: t("settings.backups.export.send") }));
  await waitFor(() => expect(requests).toEqual(["POST /api/v1/backups/plans/2/snapshots/abc01234/drive/4"]));
  expect(await screen.findByText(/LarOS Backups\/copy.tar/)).toBeTruthy();
});

it("disables sending if no drive is writable", async () => {
  setTransport(async () => json(200, { drives: [{ ...drive, readOnly: true }] }));
  render(<ExportDriveDialog planId={2} snapshot="abc01234" onClose={() => {}} />);
  expect(await screen.findByText(t("settings.backups.export.connect"))).toBeTruthy();
  expect(screen.getByRole("button", { name: t("settings.backups.export.send") }).hasAttribute("disabled")).toBe(true);
});
