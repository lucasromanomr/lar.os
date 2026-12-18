// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import type { BackupReplicaDto } from "@/api/generated/BackupReplicaDto";
import { json, noContent } from "@/api/mocks/respond";
import { t } from "@/i18n";
import { ReplicaGroup } from "./ReplicaGroup";

const path = "/api/v1/backups/plans/2/replica";
const replica: BackupReplicaDto = {
  driveId: 4, driveName: "Family", folder: "LarOS Backups/replica-123", keepLast: 3,
  pending: 0, sent: 1, missed: 0, sending: false, retryAt: null, lastSent: "2026-12-10T02:10:00Z",
};

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

it("only enables future copies after confirming a writable connection and bounded retention", async () => {
  let target: BackupReplicaDto | null = null;
  const calls: unknown[] = [];
  setTransport(async (url, init) => {
    if (url.endsWith("/cloud-drives")) {
      const drive = { id: 4, name: "Family", provider: "googleDrive", state: "mounted", readOnly: false };
      return json(200, { drives: [{ ...drive, id: 3, name: "Read-only", readOnly: true }, drive] });
    }
    if (init?.method === "PUT") {
      const body = JSON.parse(String(init.body));
      calls.push({ url, body });
      target = { ...replica, ...body };
      return noContent();
    }
    return json(200, target);
  });
  render(<ReplicaGroup planId={2} busy={false} />);
  fireEvent.click(await screen.findByRole("button", { name: t("settings.backups.replica.enable") }));
  expect(await screen.findByText("Family")).toBeTruthy();
  expect(screen.queryByText("Read-only")).toBeNull();
  const keep = screen.getByLabelText(t("settings.backups.replica.retention"));
  fireEvent.change(keep, { target: { value: "101" } });
  const save = screen.getByRole("button", { name: t("common.save") });
  expect(save.hasAttribute("disabled")).toBe(true);
  expect(calls).toEqual([]);
  fireEvent.change(keep, { target: { value: "5" } });
  fireEvent.click(save);
  expect(await screen.findByText(t("settings.backups.replica.keep", { count: 5 }))).toBeTruthy();
  expect(calls).toEqual([{ url: path, body: { driveId: 4, keepLast: 5 } }]);
});

it("retries only the pending queue and shows delivery separately", async () => {
  let queued = true;
  const calls: string[] = [];
  setTransport(async (url, init) => {
    if (init?.method === "POST") {
      calls.push(url);
      queued = false;
      return new Response(null, { status: 202 });
    }
    return json(200, queued ? { ...replica, pending: 2, retryAt: "2026-12-10T02:40:00Z" } : replica);
  });
  render(<ReplicaGroup planId={2} busy={false} />);
  fireEvent.click(await screen.findByRole("button", { name: t("common.retry") }));
  await waitFor(() => expect(calls).toEqual([path + "/retry"]));
  await waitFor(() => expect(screen.queryByRole("button", { name: t("common.retry") })).toBeNull());
  expect(screen.getByRole("status").textContent).toContain("1");
});

it("can disable a disconnected drive after confirming pending work will stop", async () => {
  const calls: string[] = [];
  setTransport(async (url, init) => {
    if (url.endsWith("/cloud-drives")) return json(200, { drives: [] });
    if (init?.method === "DELETE") { calls.push(url); return noContent(); }
    return json(200, calls.length ? null : replica);
  });
  render(<ReplicaGroup planId={2} busy={false} />);
  fireEvent.click(await screen.findByRole("button", { name: t("settings.backups.replica.manage") }));
  const dialog = within(await screen.findByRole("dialog"));
  expect(await dialog.findByText(t("settings.backups.export.connect"))).toBeTruthy();
  const stop = () => fireEvent.click(dialog.getByRole("button", { name: t("settings.backups.replica.stop") }));
  stop();
  expect(calls).toEqual([]);
  expect(dialog.getByText(t("settings.backups.replica.stopHint", { folder: replica.folder }))).toBeTruthy();
  stop();
  expect(await screen.findByText(t("settings.backups.replica.off"))).toBeTruthy();
  expect(calls).toEqual([path]);
});
