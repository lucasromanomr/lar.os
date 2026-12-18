// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { t } from "@/i18n";
import type { ViewLine } from "./logFeed";
import { cleanLogText } from "./logRows";
import { defaultLogDates } from "./logTime";
import { LogFeedViewer } from "./LogFeedViewer";
import { saveFile } from "./saveFile";

vi.mock("./saveFile", () => ({ saveFile: vi.fn() }));

afterEach(cleanup);

it("shows one clock, dated rows, fields, origins and a repeat badge, and copies visible lines", async () => {
  const first: ViewLine = {
    at: "2026-12-11T12:00:28Z", service: "lar", source: "stdout", origin: "app", level: "info",
    target: "lar::store_wiring", text: "app catalog refreshed", fields: [{ key: "apps", value: "266" }],
  };
  const repeat = { ...first, at: "2026-12-11T12:00:30Z" };
  const system: ViewLine = {
    at: "2026-12-12T12:00:30Z", service: "systemd", source: "stderr", origin: "system", level: "warn",
    text: "lar.service: State 'stop-sigterm' timed out. Killing.",
  };
  const lines = [first, repeat, system];
  const writeText = vi.fn().mockResolvedValue(undefined);
  const restore = Object.getOwnPropertyDescriptor(navigator, "clipboard");
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
  try {
    render(<LogFeedViewer feed={{ fileName: "logs.txt", journal: true, load: async () => lines }} />);
    const log = await screen.findByRole("region", { name: t("installed.logs") });
    const row = (await within(log).findByText(first.text)).closest("li");
    if (!row) throw new Error("Missing log row");
    const at = defaultLogDates.time(first.at);
    const last = defaultLogDates.time(repeat.at);
    expect(within(row).getByText(at?.clock ?? "").getAttribute("datetime")).toBe(first.at);
    expect(within(row).getByTitle(first.target ?? "").textContent).toBe("store_wiring");
    expect(within(row).getByText(t("installed.logsLevel.info"))).toBeTruthy();
    expect(within(row).getByText("266")).toBeTruthy();
    expect(within(row).getByTitle(t("installed.logsRange", { first: at?.full ?? "", last: last?.full ?? "" })).textContent).toBe("×2");
    expect(within(log).getByText(defaultLogDates.day(first.at) ?? "")).toBeTruthy();
    expect(within(log).getByText(defaultLogDates.day(system.at) ?? "")).toBeTruthy();
    expect(within(log).getByText(t("installed.logsSystem"))).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: t("installed.logsCopy") }));
    expect(await screen.findByText(t("installed.logsCopied"))).toBeTruthy();
    expect(writeText).toHaveBeenLastCalledWith(cleanLogText(lines));
    fireEvent.click(within(row).getByRole("button", { name: t("installed.logsCopyLine") }));
    expect(writeText).toHaveBeenLastCalledWith(cleanLogText([first]));
  } finally {
    if (restore) Object.defineProperty(navigator, "clipboard", restore);
    else Reflect.deleteProperty(navigator, "clipboard");
  }
});

it("downloads app logs from the server and journal lines as clean local text", async () => {
  const line: ViewLine = { at: "2026-12-11T12:00:28Z", service: "web", source: "stdout", text: "ready" };
  const downloadUrl = vi.fn((service: string | null) => "/server/" + (service ?? "all"));
  render(<LogFeedViewer feed={{ fileName: "app-logs.txt", load: async () => [line], downloadUrl }} />);
  await screen.findByText(line.text);
  fireEvent.click(screen.getByRole("button", { name: t("installed.logsDownload") }));
  expect(downloadUrl).toHaveBeenCalledWith(null);
  expect(saveFile).toHaveBeenLastCalledWith("/server/all", "");
  cleanup();

  render(<LogFeedViewer feed={{ fileName: "lar-logs.txt", journal: true, load: async () => [line] }} />);
  await screen.findByText(line.text);
  fireEvent.click(screen.getByRole("button", { name: t("installed.logsDownload") }));
  expect(saveFile).toHaveBeenLastCalledWith(expect.stringMatching(/^blob:/), "lar-logs.txt");
});
