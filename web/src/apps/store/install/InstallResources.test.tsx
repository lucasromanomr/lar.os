// @vitest-environment happy-dom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { InstallResources } from "./InstallResources";

const installCost = vi.hoisted(() => vi.fn());
vi.mock("@/api/appJobs", () => ({ jobsApi: { installCost } }));
afterEach(cleanup);

it("shows exact zero only when the reviewed image is cached", async () => {
  installCost.mockResolvedValue({ arch: "amd64", freeBytes: null, cachedBytes: 8192, downloadBytes: 0 });
  render(<InstallResources id="laros--notes" />);
  expect(await screen.findByText(formatBytes(0, locale))).toBeDefined();
  expect(screen.getByText(t("apps.store.readiness.cached", { size: formatBytes(8192, locale) }))).toBeDefined();
  expect(screen.getByText(t("apps.store.readiness.unknown"))).toBeDefined();
});

it("explains low Docker storage without disabling the plan", async () => {
  installCost.mockResolvedValue({ arch: "arm64", freeBytes: 1000, cachedBytes: 0, downloadBytes: 5000 });
  render(<InstallResources id="laros--notes" />);
  expect(await screen.findByText(t("apps.store.readiness.low"))).toBeDefined();
  expect(screen.getByText("ARM64")).toBeDefined();
});

it("does not turn offline or missing estimates into zero", async () => {
  installCost.mockRejectedValue(new Error("offline"));
  render(<InstallResources id="other" />);
  expect(await screen.findAllByText(t("apps.store.readiness.unknown"))).toHaveLength(2);
  expect(screen.queryByText(formatBytes(0, locale))).toBeNull();
});
