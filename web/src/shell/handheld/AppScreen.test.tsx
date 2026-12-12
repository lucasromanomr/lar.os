// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AppManifest } from "@/apps/types";
import { Box } from "@/design/icons";
import { t } from "@/i18n";
import { AppScreen } from "./AppScreen";
import styles from "./Handheld.module.css";

function Broken(): never {
  throw new Error("chunk missing");
}

const app: AppManifest = { id: "broken", titleKey: "apps.store", icon: Box, tone: "blue", window: { width: 400, height: 300 }, Component: Broken };

describe("AppScreen", () => {
  afterEach(cleanup);

  it("only settles the active exit, ignoring children and late entry events", () => {
    const close = vi.fn();
    const { container } = render(
      <AppScreen app={{ ...app, Component: () => null }} leaving="back" onLeave={vi.fn()} onClose={close} />,
    );
    const frame = container.querySelector('[role="dialog"]');
    const header = container.querySelector("header");
    if (!frame || !header) throw new Error("Missing frame");
    const end = (target: Element, name: string | undefined) => {
      fireEvent(target, Object.assign(new Event("animationend", { bubbles: true }), { animationName: name }));
    };
    end(header, styles.back);
    end(frame, styles.rise);
    end(frame, styles.close);
    expect(close).not.toHaveBeenCalled();
    end(frame, styles.back);
    expect(close).toHaveBeenCalledOnce();
  });

  it("keeps the screen and offers a reload when the app cannot start", () => {
    const quiet = vi.spyOn(console, "error").mockImplementation(() => {});
    render(<AppScreen app={app} onLeave={() => {}} onClose={() => {}} />);
    expect(screen.getByText(t("shell.appFailed"))).toBeTruthy();
    expect(screen.getByRole("button", { name: t("shell.reload") })).toBeTruthy();
    expect(screen.getByRole("button", { name: t("window.close") })).toBeTruthy();
    quiet.mockRestore();
  });
});
