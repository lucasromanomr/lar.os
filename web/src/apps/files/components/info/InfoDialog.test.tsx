// @vitest-environment happy-dom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { t } from "@/i18n";
import { InfoDialog } from "./InfoDialog";

const info = vi.hoisted(() => vi.fn());
vi.mock("@/api/files", () => ({ filesApi: { info } }));
vi.mock("../../hooks/useShared", () => ({ useShareMark: () => null }));
const entry = { kind: "dir" as const, name: "Media", path: "Media", modified: "2026-12-01T00:00:00Z", sizeBytes: 0 };
afterEach(cleanup);

it("names every app using the folder, including its subfolders", async () => {
  info.mockResolvedValue({ files: 2, bytes: 5, folders: 1, truncated: false, mountedBy: ["Player", "Radio"] });
  render(<InfoDialog entry={entry} onClose={vi.fn()} />);
  expect(await screen.findByText("Player")).toBeTruthy();
  expect(screen.getByText("Radio")).toBeTruthy();
  expect(screen.getByText(t("files.info.mountedHint"))).toBeTruthy();
});
