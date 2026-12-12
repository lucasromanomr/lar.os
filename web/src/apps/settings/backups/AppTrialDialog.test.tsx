// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import type { SnapshotDto } from "@/api/generated/SnapshotDto";
import { failure, noContent } from "@/api/mocks/respond";
import { t } from "@/i18n";
import { SnapshotList } from "./SnapshotList";

const snapshot: SnapshotDto = {
  id: "0123456789abcdef", subject: { kind: "app", name: "laros--memos" },
  time: "2026-12-12T11:00:00Z", sizeBytes: 200_000, paths: ["/DATA/AppData/laros--memos/data"],
};

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

function open(copy: SnapshotDto = snapshot) {
  render(<SnapshotList snapshots={[copy]} planId={2} failed={false} busy={false} appNames={new Map()} onRestore={vi.fn()} />);
  fireEvent.keyDown(screen.getByRole("button"), { key: "Enter" });
  return screen.queryByRole("menuitem", { name: t("settings.backups.trial.title") });
}

it("asks before checking only this copy and keeps app recovery separate", async () => {
  const calls: string[] = [];
  setTransport(async (url, init) => {
    calls.push(`${init?.method} ${url}`);
    return noContent();
  });
  fireEvent.click(open()!);
  expect(calls).toEqual([]);
  fireEvent.click(await screen.findByRole("button", { name: t("settings.backups.trial.start") }));
  expect(await screen.findByText(t("settings.backups.trial.passed"))).toBeTruthy();
  expect(calls).toEqual(["POST /api/v1/backups/plans/2/snapshots/0123456789abcdef/test-app"]);
  expect(screen.queryByRole("button", { name: t("settings.backups.trial.start") })).toBeNull();
});

it("explains an isolation skip separately from a broken database and allows retrying", async () => {
  let code = "backup_trial_isolation";
  setTransport(async () => failure(409, code, "Untranslated diagnostic"));
  fireEvent.click(open()!);
  fireEvent.click(await screen.findByRole("button", { name: t("settings.backups.trial.start") }));
  expect((await screen.findByRole("alert")).textContent).toBe(t("errors.backupTrialIsolation"));
  code = "backup_trial_startup";
  fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
  expect(await screen.findByText(t("errors.backupTrialStartup"))).toBeTruthy();
  expect(screen.queryByText("Untranslated diagnostic")).toBeNull();
});

it("offers separate recovery only for protected update points", () => {
  expect(open({ ...snapshot, subject: { kind: "appUpdate", name: "laros--memos" } })).toBeNull();
  const name = t("settings.backups.subject.appUpdate", { name: "laros--memos" });
  expect(screen.getByText(name)).toBeTruthy();
  expect(screen.queryByRole("menuitem", { name: t("settings.backups.restore.appAction", { name }) })).toBeNull();
  expect(screen.getByRole("menuitem", { name: t("settings.backups.restore.folderAction") })).toBeTruthy();
});

it.each([
  { ...snapshot, subject: { kind: "appSettings", name: "laros--memos" } },
  { ...snapshot, subject: { kind: "app", name: "other" } },
  { ...snapshot, paths: ["/DATA/custom-data"] },
] satisfies SnapshotDto[])("hides unsupported copies %#", (copy) => {
  expect(open(copy)).toBeNull();
});
