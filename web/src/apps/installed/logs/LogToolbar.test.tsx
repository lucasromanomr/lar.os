// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "@/i18n";
import { LogToolbar } from "./LogToolbar";

const props = (over: Partial<Parameters<typeof LogToolbar>[0]> = {}): Parameters<typeof LogToolbar>[0] => ({
  state: "live",
  onTogglePause: vi.fn(),
  query: "",
  onQuery: vi.fn(),
  hits: 0,
  at: -1,
  onStep: vi.fn(),
  services: ["web"],
  compact: false,
  filters: { level: "all", source: "" },
  onFilters: vi.fn(),
  hasLines: true,
  onCopy: vi.fn(),
  onDownload: vi.fn(),
  ...over,
});

afterEach(cleanup);

describe("LogToolbar", () => {
  it("counts the matches and steps through them", () => {
    const p = props({ query: "timed", hits: 4, at: 1 });
    render(<LogToolbar {...p} />);
    expect(screen.getByText(t("installed.logsMatch", { at: 2, count: 4 }))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("installed.logsNext") }));
    fireEvent.click(screen.getByRole("button", { name: t("installed.logsPrevious") }));
    expect(p.onStep).toHaveBeenNthCalledWith(1, 1);
    expect(p.onStep).toHaveBeenNthCalledWith(2, -1);
  });

  it("says when nothing matches and disables stepping", () => {
    render(<LogToolbar {...props({ query: "nope" })} />);
    expect(screen.getByText(t("installed.logsNoMatch"))).toBeTruthy();
    expect(screen.getByRole("button", { name: t("installed.logsNext") }).hasAttribute("disabled")).toBe(true);
  });

  it("downloads, pauses and resumes", () => {
    const p = props();
    const { rerender } = render(<LogToolbar {...p} />);
    fireEvent.click(screen.getByRole("button", { name: t("installed.logsDownload") }));
    fireEvent.click(screen.getByRole("button", { name: t("installed.pause") }));
    expect(p.onDownload).toHaveBeenCalledOnce();
    expect(p.onTogglePause).toHaveBeenCalledOnce();
    rerender(<LogToolbar {...p} state="paused" />);
    expect(screen.getByRole("button", { name: t("installed.resume") })).toBeTruthy();
  });

  it("offers the service filter only for several services", () => {
    const { rerender } = render(<LogToolbar {...props()} />);
    expect(screen.queryByLabelText(t("installed.logsService"))).toBeNull();
    rerender(<LogToolbar {...props({ services: ["web", "db"] })} />);
    expect(screen.getAllByLabelText(t("installed.logsService")).length).toBeGreaterThan(0);
  });
});

it("selects severity and journal origin from the compact filters menu", async () => {
  const p = props({ compact: true, journal: true });
  render(<LogToolbar {...p} />);
  const trigger = screen.getByRole("button", { name: t("installed.logsFilters") });
  fireEvent.keyDown(trigger, { key: "ArrowDown" });
  const warning = await screen.findByRole("menuitemcheckbox", { name: t("installed.logsWarningsUp") });
  fireEvent.click(warning);
  expect(p.onFilters).toHaveBeenCalledWith({ level: "warn", source: "" });
  fireEvent.keyDown(trigger, { key: "ArrowDown" });
  const system = await screen.findByRole("menuitemcheckbox", { name: t("installed.logsSystem") });
  fireEvent.click(system);
  expect(p.onFilters).toHaveBeenCalledWith({ level: "all", source: "system" });
});
