// @vitest-environment happy-dom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AppManifest } from "@/apps/types";
import { Box } from "@/design/icons";
import { t } from "@/i18n";
import { AppScreen } from "./AppScreen";

function Broken(): never {
  throw new Error("chunk missing");
}

const app: AppManifest = { id: "broken", titleKey: "apps.store", icon: Box, tone: "blue", window: { width: 400, height: 300 }, Component: Broken };

describe("AppScreen", () => {
  afterEach(cleanup);

  it("keeps the screen and offers a reload when the app cannot start", () => {
    const quiet = vi.spyOn(console, "error").mockImplementation(() => {});
    render(<AppScreen app={app} onClose={() => {}} />);
    expect(screen.getByText(t("shell.appFailed"))).toBeTruthy();
    expect(screen.getByRole("button", { name: t("shell.reload") })).toBeTruthy();
    expect(screen.getByRole("button", { name: t("window.close") })).toBeTruthy();
    quiet.mockRestore();
  });
});
