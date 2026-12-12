// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { settingsMock } from "@/api/mocks/settings";
import * as settingsNavigation from "@/apps/settings/navigation";
import { getServerSettings, resetServerSettings } from "@/shell/common/serverSettings";
import { storeStep, storedStep } from "./steps";
import { Welcome } from "./Welcome";

const patches: unknown[] = [];
/** Trial mode as the summary reports it, and whether the server refuses a zone change. */
let trial = false;
const json = (status: number, body: unknown) => new Response(JSON.stringify(body), { status });
setTransport(async (input, init) => {
  const url = new URL(String(input), "http://lar.test");
  const body = typeof init?.body === "string" ? (JSON.parse(init.body) as unknown) : undefined;
  if (url.pathname === "/api/v1/system/summary") return trial ? json(200, { trial: true }) : new Response(null, { status: 404 });
  if (init?.method === "PATCH") {
    patches.push(body);
    if (trial && body && typeof body === "object" && "timezone" in body) {
      return json(403, { error: "disabled in trial mode", code: "trial_mode" });
    }
  }
  const answer = settingsMock(init?.method ?? "GET", url, body);
  return answer ?? new Response(null, { status: 404 });
});

describe("Welcome", () => {
  // Unmount first: unmounting flushes the last pending effect, which stores the step the test
  // ended on. Clearing before that let a late effect leave "appearance" for the next test.
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
    resetServerSettings();
    storeStep(null);
    history.replaceState(null, "", "/");
    patches.length = 0;
    trial = false;
  });
  beforeEach(() => storeStep(null));

  it("in trial mode shows the server's time zone read-only and sends only the name", async () => {
    trial = true;
    storeStep("server");
    render(<Welcome onDone={vi.fn()} />);
    fireEvent.change(await screen.findByLabelText("Server name"), { target: { value: "LarOS" } });
    expect(screen.getByLabelText("Time zone").tagName).toBe("OUTPUT");
    expect(screen.getByText(/During the trial, LarOS uses/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Pick a look")).toBeTruthy();
    expect(patches).toEqual([{ name: "LarOS" }]);
  });

  it("walks through every step, saving as it goes", async () => {
    const onDone = vi.fn();
    render(<Welcome onDone={onDone} />);
    fireEvent.click(await screen.findByRole("button", { name: /English/ }));
    expect(await screen.findByLabelText("Server name")).toBeTruthy();
    await waitFor(() => expect(storedStep()).toBe("server"));

    fireEvent.change(screen.getByLabelText("Server name"), { target: { value: "Casa" } });
    fireEvent.change(screen.getByLabelText("Time zone"), { target: { value: "America/Sao_Paulo" } });
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Pick a look")).toBeTruthy();
    expect(patches).toContainEqual({ name: "Casa", timezone: "America/Sao_Paulo" });
    expect(getServerSettings()?.name).toBe("Casa"); // the shell sees it too

    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    fireEvent.click(await screen.findByRole("button", { name: "Start using LarOS" }));
    expect(onDone).toHaveBeenCalledOnce();
    expect(storedStep()).toBeNull();
    await waitFor(() => expect(patches.at(-1)).toMatchObject({ theme: expect.any(String), accent: expect.any(String) }));
  });

  it("lets every optional step be skipped and resumes where it was", () => {
    storeStep("appearance");
    render(<Welcome onDone={vi.fn()} />);
    expect(screen.getByText("Pick a look")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Skip" }));
    expect(screen.getByText("LarOS is ready")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
  });

  it.each([
    ["Open Files", "files", null],
    ["Find your first app", "store", null],
    ["Recover from backup", "settings", "backups"],
    ["Explore tutorials", "settings", "tutorials"],
  ] as const)("closes the wizard and launches the right destination for %s", (label, app, page) => {
    const onDone = vi.fn();
    const settings = vi.spyOn(settingsNavigation, "openSettingsPage");
    history.replaceState(null, "", "/?debug=viewport");
    storeStep("done");
    render(<Welcome onDone={onDone} />);

    fireEvent.click(screen.getByRole("button", { name: label }));

    const params = new URLSearchParams(location.search);
    expect(params.get("open")).toBe(app);
    expect(params.get("debug")).toBe("viewport");
    expect(onDone).toHaveBeenCalledOnce();
    expect(storedStep()).toBeNull();
    expect(settings.mock.calls).toEqual(page ? [[page]] : []);
  });

  it("keeps saved server settings when going back", async () => {
    storeStep("server");
    render(<Welcome onDone={vi.fn()} />);
    fireEvent.change(await screen.findByLabelText("Server name"), { target: { value: "Casa" } });
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Pick a look")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(((await screen.findByLabelText("Server name")) as HTMLInputElement).value).toBe("Casa");
  });

  it("offers Skip on the language step without saving", () => {
    render(<Welcome onDone={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Skip" }));
    expect(patches).toHaveLength(0);
  });

  it("keeps UTC once chosen, even on a device in another zone", async () => {
    const real = Intl.DateTimeFormat.prototype.resolvedOptions;
    vi.spyOn(Intl.DateTimeFormat.prototype, "resolvedOptions").mockImplementation(function (this: Intl.DateTimeFormat) {
      return { ...real.call(this), timeZone: "Europe/Lisbon" };
    });
    storeStep("server");
    render(<Welcome onDone={vi.fn()} />);
    const zone = (await screen.findByLabelText("Time zone")) as HTMLSelectElement;
    fireEvent.change(zone, { target: { value: "UTC" } });
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Pick a look")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(((await screen.findByLabelText("Time zone")) as HTMLSelectElement).value).toBe("UTC");
  });

  it("marks the current language and keeps Skip off while the choice is saved", async () => {
    render(<Welcome onDone={vi.fn()} />);
    const english = screen.getByRole("button", { name: /English/ });
    expect(english.getAttribute("aria-current")).toBe("true");
    fireEvent.click(english);
    expect((screen.getByRole("button", { name: "Skip" }) as HTMLButtonElement).disabled).toBe(true);
    expect(await screen.findByLabelText("Server name")).toBeTruthy();
  });
});
