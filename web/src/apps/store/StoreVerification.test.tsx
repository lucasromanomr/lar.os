// @vitest-environment happy-dom
import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { t } from "@/i18n";
import { SELECTION } from "./selection";
import { StoreVerification } from "./StoreVerification";

const app = {
  storeId: SELECTION, version: "1.2",
  verification: {
    image: "notes:1.2", index: "sha256:index", checked: "2026-12-12",
    platforms: [
      { arch: "amd64", manifest: "sha256:1", installed: "2026-12-11", restored: null },
      { arch: "arm64", manifest: "sha256:2", installed: null, restored: null },
    ],
  },
};

afterEach(cleanup);

it("distinguishes registry evidence from actual installs and restores per processor", () => {
  render(<StoreVerification app={app} />);
  const arm = within(screen.getByText("ARM64").parentElement!);
  const x86 = within(screen.getByText("x86_64").parentElement!);
  expect(arm.getAllByText(t("apps.store.readiness.untested"))).toHaveLength(2);
  expect(x86.getAllByText(t("apps.store.readiness.untested"))).toHaveLength(1);
  expect(x86.getByText("x86_64").parentElement?.querySelector("time[datetime='2026-12-11']")).toBeTruthy();
  expect(screen.getByText("sha256:index")).toBeDefined();
});

it("never gives a downloaded catalog the bundled checks", () => {
  const { container } = render(<StoreVerification app={{ ...app, storeId: "thirdparty" }} />);
  expect(container.childElementCount).toBe(0);
});
