// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import type { SettingsDto } from "@/api/generated/SettingsDto";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";
import { getMockSettings, settingsMock } from "@/api/mocks/settings";
import { resetUpdatesMock, updatesMock } from "@/api/mocks/updates";
import { resetServerSettings } from "@/shell/common/serverSettings";
import { SoftwareUpdateGroup } from "./SoftwareUpdateGroup";

/** Serves the `VITE_MOCK` backend, records every call and lets a test answer some paths itself. */
function serve(calls: string[], override: (path: string) => Response | undefined = () => undefined) {
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    calls.push(`${method} ${url}`);
    const parsed = new URL(url, "http://lar.test");
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    const answer = override(parsed.pathname) ?? updatesMock(method, parsed, body) ?? settingsMock(method, parsed, body);
    return Promise.resolve(answer ?? new Response(null, { status: 404 }));
  });
}

function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });
}

const settings = (): SettingsDto => ({ ...getMockSettings() });

beforeEach(() => {
  resetUpdatesMock();
  resetServerSettings();
});
afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("SoftwareUpdateGroup", () => {
  it("checks, shows what's new and starts the install", async () => {
    const calls: string[] = [];
    serve(calls);
    render(<SoftwareUpdateGroup settings={settings()} />);
    expect(await screen.findByText("Not checked yet")).toBeTruthy();
    expect(screen.getByText("0.1.0")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Check now" }));
    expect(await screen.findByText("LarOS 0.2.0 is available")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "What's new" }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText("Faster file search.")).toBeTruthy();
    fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));

    fireEvent.click(screen.getByRole("button", { name: "Update now" }));
    await waitFor(() => expect(calls).toContain("POST /api/v1/updates/install"));
    expect(await screen.findByRole("progressbar", { name: "Download progress" })).toBeTruthy();
    expect((screen.getByRole("button", { name: "Check now" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("words a failed check from its code", async () => {
    serve([], (path) => (path === "/api/v1/updates/check" ? json(503, { error: "down", code: "update_check_failed" }) : undefined));
    render(<SoftwareUpdateGroup settings={settings()} />);
    fireEvent.click(await screen.findByRole("button", { name: "Check now" }));
    expect((await screen.findByRole("alert")).textContent).toBe("Could not reach GitHub to check for updates. Try again later.");
  });

  it("shows the failure the server recorded", async () => {
    const failed: UpdateStatusDto = {
      enabled: true, currentVersion: "0.1.0", channel: "stable", latest: null, updateAvailable: false, autoInstall: false,
      lastCheckedAt: null, state: "failed", progress: null, errorCode: "update_checksum_mismatch", retryAt: null,
    };
    serve([], (path) => (path === "/api/v1/updates" ? json(200, failed) : undefined));
    render(<SoftwareUpdateGroup settings={settings()} />);
    expect((await screen.findByRole("alert")).textContent).toBe("The downloaded update was damaged and was discarded. Try again.");
  });

  it("shows the GitHub retry time for both a manual check and the saved status", async () => {
    const retryAt = "2026-12-11T13:30:00Z";
    const time = new Intl.DateTimeFormat("en", { timeStyle: "short" }).format(new Date(retryAt));
    const message = "GitHub is limiting requests from your network right now. LarOS will try again after " + time + ".";
    let limited = false;
    serve([], (path) => {
      if (path === "/api/v1/updates/check") {
        limited = true;
        return json(429, { error: "quota", code: "update_rate_limited", params: { retryAt } });
      }
      if (limited && path === "/api/v1/updates") {
        const status: UpdateStatusDto = {
          enabled: true, currentVersion: "0.1.0", channel: "stable", latest: null, updateAvailable: false,
          autoInstall: false, lastCheckedAt: null, state: "failed", progress: null, errorCode: "update_rate_limited", retryAt,
        };
        return json(200, status);
      }
      return undefined;
    });
    const mounted = render(<SoftwareUpdateGroup settings={settings()} />);
    fireEvent.click(await screen.findByRole("button", { name: "Check now" }));
    expect((await screen.findByRole("alert")).textContent).toBe(message);
    mounted.unmount();
    render(<SoftwareUpdateGroup settings={settings()} />);
    expect((await screen.findByRole("alert")).textContent).toBe(message);
  });

  it("says when updates are off and locks the switch", async () => {
    const off: UpdateStatusDto = {
      enabled: false, currentVersion: "0.1.0", channel: "stable", latest: null, updateAvailable: false, autoInstall: false,
      lastCheckedAt: null, state: "idle", progress: null, errorCode: null, retryAt: null,
    };
    serve([], (path) => (path === "/api/v1/updates" ? json(200, off) : undefined));
    render(<SoftwareUpdateGroup settings={settings()} />);
    expect(await screen.findByText("Updates are off on this server.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Check now" })).toBeNull();
    expect((screen.getByRole("switch", { name: "Install automatically" }) as HTMLInputElement).disabled).toBe(true);
  });

  it("saves the automatic install with the settings", async () => {
    const calls: string[] = [];
    serve(calls);
    render(<SoftwareUpdateGroup settings={settings()} />);
    await screen.findByText("Not checked yet");
    fireEvent.click(screen.getByRole("switch", { name: "Install automatically" }));
    await waitFor(() => expect(calls).toContain("PATCH /api/v1/settings"));
    expect(getMockSettings().autoInstallUpdates).toBe(true);
  });
});
