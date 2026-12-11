// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { resetUpdatesMock, updatesMock } from "@/api/mocks/updates";
import { SoftwareUpdateGroup } from "@/apps/settings/general/SoftwareUpdateGroup";
import { UpdatesWidget } from "@/shell/desktop/widgets/server/UpdatesWidget";
import { UpdateProgressProvider } from "./UpdateProgressProvider";

async function tick(ms: number) {
  await act(async () => void await vi.advanceTimersByTimeAsync(ms));
}

async function click(name: string) {
  await act(async () => void fireEvent.click(screen.getByRole("button", { name })));
}

const dialog = () => within(screen.getByRole("dialog", { name: "Software update" }));

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date("2026-12-11T12:00:00Z"));
  resetUpdatesMock();
  setTransport((path, init) => {
    const response = updatesMock(init?.method ?? "GET", new URL(path, window.location.href), undefined);
    return Promise.resolve(response ?? new Response(null, { status: 404 }));
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetUpdatesMock();
  history.replaceState(null, "", "/");
  setTransport(() => Promise.reject(new Error("no network in tests")));
});

describe("self-update progress", () => {
  it.each([
    { rollback: false, result: "Updated to version 0.2.0", lastLine: "The new release is healthy" },
    { rollback: true, result: "Update failed, went back to version 0.1.0", lastLine: "Previous release is healthy" },
  ])("follows a mock install through restart and completion (rollback: $rollback)", async ({ rollback, result, lastLine }) => {
    if (rollback) history.replaceState(null, "", "/?update=rollback");
    await act(async () => {
      render(<UpdateProgressProvider><SoftwareUpdateGroup settings={null} /></UpdateProgressProvider>);
    });
    await click("Check now");
    await click("Update now");

    const steps = dialog().getByRole("list", { name: "Update steps" });
    expect(within(steps).getByText("Verify checksum")).toBeTruthy();
    expect(within(steps).getAllByText("Pending")).toHaveLength(4);
    await tick(2000);
    expect(dialog().getByRole("progressbar", { name: "Download progress" }).getAttribute("aria-valuenow")).toBe("50");
    expect(dialog().getByText("Downloaded 50%")).toBeTruthy();
    await tick(2000);
    expect(within(steps).getByText("Verify checksum").closest("li")?.getAttribute("aria-current")).toBe("step");
    await tick(5000);
    expect(dialog().getByText("Restarting LarOS, reconnecting…").getAttribute("role")).toBe("status");
    expect(dialog().getByText("Downloaded 50%")).toBeTruthy();
    expect(dialog().queryByRole("alert")).toBeNull();
    await tick(3000);
    expect(dialog().queryByText("Restarting LarOS, reconnecting…")).toBeNull();
    expect(within(steps).getByText("Health check").closest("li")?.getAttribute("aria-current")).toBe("step");
    await tick(2000);
    const recovery = within(steps).queryByText("Roll back")?.closest("li");
    expect(recovery?.getAttribute("aria-current") ?? null).toBe(rollback ? "step" : null);
    await tick(3000);
    expect(dialog().getByText(result)).toBeTruthy();
    expect(dialog().getByText(lastLine)).toBeTruthy();
    expect(Boolean(dialog().queryByRole("button", { name: "Reload page" }))).toBe(!rollback);
  });

  it("opens for an install already running and stays dismissed until requested again", async () => {
    const url = (path: string) => new URL(`/api/v1/updates${path}`, window.location.href);
    updatesMock("POST", url("/check"), undefined);
    updatesMock("POST", url("/install"), undefined);

    await act(async () => {
      render(<UpdateProgressProvider><UpdatesWidget /></UpdateProgressProvider>);
    });
    expect(dialog().getByText("Downloading the release archive")).toBeTruthy();
    await act(async () => fireEvent.click(dialog().getByText("Close")));
    await tick(1000);
    expect(screen.queryByRole("dialog")).toBeNull();

    await click("View update log");
    expect(dialog().getByText("Downloaded 25%")).toBeTruthy();
  });
});
