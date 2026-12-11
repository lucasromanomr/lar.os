// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { StoreSourceDto } from "@/api/apps";
import { ApiError } from "@/api/client";
import { SourcesPage } from "./SourcesPage";

const api = vi.hoisted(() => ({ addSource: vi.fn(), setSourceEnabled: vi.fn(), removeSource: vi.fn() }));
vi.mock("@/api/apps", () => ({ storeApi: api }));

const casaos: StoreSourceDto = { id: "casaos", name: "CasaOS", url: "https://example.com/main.zip", kind: "casaos", enabled: true, builtin: true, appCount: 180 };
const bear: StoreSourceDto = { id: "bigbear", name: "Big Bear", url: "https://github.com/bigbeartechworld/big-bear-casaos/archive/refs/heads/master.zip", kind: "casaos", enabled: false, builtin: false, appCount: 0 };

const sparkles: StoreSourceDto = { id: "sparkles", name: "Sparkles", url: "https://github.com/a/b/archive/refs/heads/main.zip", kind: "umbrel", enabled: true, builtin: false, appCount: 3 };

afterEach(() => vi.clearAllMocks());

describe("SourcesPage", () => {
  it("marks umbrelOS stores", () => {
    render(<SourcesPage sources={[casaos, sparkles]} onChanged={vi.fn()} />);
    const row = screen.getByText("Sparkles").closest("span");
    expect(row?.textContent).toContain("umbrelOS");
  });


  it("lists sources, hides Remove for the built-in one and lists every known store", () => {
    render(<SourcesPage sources={[casaos, bear]} onChanged={vi.fn()} />);
    expect(screen.getByText("180 apps · example.com")).toBeTruthy();
    expect(screen.getByText("Off · github.com")).toBeTruthy();
    expect(screen.getAllByRole("button", { name: "Remove" })).toHaveLength(1);
    expect(screen.getByText("LinuxServer")).toBeTruthy();
    expect(screen.getByRole("button", { name: /^Runtipi/ })).toBeTruthy();
    expect(screen.getAllByText("Added")).toHaveLength(1);
  });

  it("shows a known store's details without adding it", () => {
    render(<SourcesPage sources={[casaos]} onChanged={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: /^umbrelOS/ }));
    expect(screen.getByText("Umbrel")).toBeTruthy();
    expect(screen.getByText(/cannot run outside umbrelOS/)).toBeTruthy();
    expect(api.addSource).not.toHaveBeenCalled();
  });

  it("turns a source on and reports the change", async () => {
    api.setSourceEnabled.mockResolvedValue(undefined);
    const onChanged = vi.fn();
    render(<SourcesPage sources={[casaos, bear]} onChanged={onChanged} />);
    fireEvent.click(screen.getByRole("switch", { name: "Use Big Bear" }));
    await waitFor(() => expect(onChanged).toHaveBeenCalled());
    expect(api.setSourceEnabled).toHaveBeenCalledWith("bigbear", true);
  });

  it("adds a known store from its sheet and words a refusal by its code", async () => {
    api.addSource.mockRejectedValue(new ApiError(400, "store_source_unreachable", "x", {}));
    render(<SourcesPage sources={[casaos]} onChanged={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: /^Big Bear/ }));
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await screen.findByText(/No store was found at this address/);
    expect(api.addSource).toHaveBeenCalledWith("Big Bear", expect.stringContaining("big-bear-casaos"));
  });
});
