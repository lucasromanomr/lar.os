// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { storeApi } from "@/api/apps";
import { t } from "@/i18n";
import { DeviceGuide } from "./DeviceGuide";
import { albumQuery, guideFor, pairingOrigin } from "./guides";
import { AlbumSearch } from "./AlbumSearch";

afterEach(() => {
  localStorage.clear();
  vi.restoreAllMocks();
});

describe("Device setup", () => {
  it("only offers reviewed guides and avoids exposing credentials or deep links", () => {
    expect(guideFor("other/immich")).toBeUndefined();
    expect(guideFor("__proto__")).toBeUndefined();
    expect(guideFor("syncthing/syncthing")?.id).toBe("sync");
    expect(pairingOrigin("https://photos.internal:8443/")).toBe("https://photos.internal:8443");
    for (const url of [null, "oops", "ssh://host", "https://app/a", "https://app/?token=secret", "https://user:pw@app/"]) {
      expect(pairingOrigin(url)).toBeNull();
    }
  });

  it("uses an exclusive next day for leap days and rejects operators and invalid dates", () => {
    expect(albumQuery("2024-02-29", "2024-02-29", "São Paulo")).toBe('after:"2024-02-29" before:"2024-03-01" label:"São Paulo"');
    expect(albumQuery("2024-05-01", "2024-12-31", "")).toContain('before:"2025-01-01"');
    expect(albumQuery("2024-03-12", "2024-03-11", "")).toBeNull();
    expect(albumQuery("2025-02-29", "2025-04-01", "")).toBeNull();
    expect(albumQuery("2025-02-01", "2025-04-01", "cat|dog")).toBeNull();
  });

  it("builds a local filter and preserves a selectable value when copying fails", async () => {
    render(<AlbumSearch />);
    for (const label of ["devices.from", "devices.until"] as const) {
      fireEvent.change(screen.getByLabelText(t(label)), { target: { value: "2025-02-01" } });
    }
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("disabled"));
    fireEvent.click(screen.getByText(t("apps.notes.copy")));
    expect(await screen.findByText(t("apps.notes.copyFailed"))).toBeTruthy();
    expect(screen.getByDisplayValue('after:"2025-02-01" before:"2025-02-02"')).toBeTruthy();
  });

  it("keeps the checklist available without a catalog and remembers user-confirmed steps", async () => {
    const apps = vi.spyOn(storeApi, "apps").mockResolvedValue([]);
    const guide = guideFor("immich-app/immich");
    if (!guide) throw new Error("Missing phone guide");
    const view = render(<DeviceGuide project="Immich" guide={guide} closeDirectory={vi.fn()} />);
    expect(apps).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button"));
    expect(await screen.findByText(t("devices.unavailable", { project: "Immich" }))).toBeTruthy();
    expect(screen.getAllByRole("switch")).toHaveLength(4);
    fireEvent.click(screen.getByRole("switch", { name: /^Open Immich/ }));
    expect(screen.getByText(t("devices.progress", { done: 1, total: 4 }))).toBeTruthy();
    view.unmount();
    render(<DeviceGuide project="Immich" guide={guide} closeDirectory={vi.fn()} />);
    fireEvent.click(screen.getByRole("button"));
    expect(await screen.findByRole("switch", { checked: true })).toBeTruthy();
  });
});
