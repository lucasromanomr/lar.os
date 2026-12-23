// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { requestOpenApp } from "@/apps/openRequests";
import { setCurrentUser } from "@/auth/currentUser";
import { t } from "@/i18n";
import type { AppDto } from "@/api/apps";
import { openAppPage } from "./appMenu";
import { PublicAppNotice } from "./PublicAppNotice";

vi.mock("@/apps/openRequests", () => ({ requestOpenApp: vi.fn() }));

const app = { id: "notes", name: "Notes", status: "running", presence: "running", publicHost: null,
  publicAccess: "unavailable", webPort: 8123, webScheme: "http", webPath: "/" } as AppDto;

afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.clearAllMocks(); setCurrentUser(null); });

it.each(["admin", "member"] as const)("explains a missing public app address for a %s without opening a port", (role) => {
  setCurrentUser({ username: "person", role });
  const open = vi.spyOn(window, "open").mockReturnValue(null);
  render(<PublicAppNotice />);
  act(() => openAppPage(app));
  expect(screen.getByText(t(`appAddresses.open.${role}`))).toBeTruthy();
  expect(open).not.toHaveBeenCalled();
  const settings = screen.queryByRole("button", { name: t("appAddresses.open.settings") });
  expect(Boolean(settings)).toBe(role === "admin");
  if (settings) fireEvent.click(settings);
  expect(vi.mocked(requestOpenApp).mock.calls).toEqual(role === "admin" ? [["settings"]] : []);
});

it("explains when an app only has an HTTPS port", () => {
  render(<PublicAppNotice />);
  act(() => openAppPage({ ...app, webScheme: "https" }));
  expect(screen.getByText(t("appAddresses.open.https"))).toBeTruthy();
});
