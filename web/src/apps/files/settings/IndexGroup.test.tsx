// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import { filesApi } from "@/api/files";
import { IndexGroup } from "./IndexGroup";

const ready = { enabled: true, ready: true, activity: "idle", items: 3, lastPass: null };

describe("IndexGroup", () => {
  afterEach(() => vi.restoreAllMocks());

  it("shows the state and turns the index off", async () => {
    vi.spyOn(filesApi, "index").mockResolvedValue(ready);
    const set = vi.spyOn(filesApi, "setIndex").mockResolvedValue({ ...ready, enabled: false, ready: false, items: 0 });
    render(<IndexGroup />);
    expect(await screen.findByText("3 items")).toBeTruthy();
    await act(async () => fireEvent.click(screen.getByRole("switch", { name: "Search index" })));
    expect(set).toHaveBeenCalledWith(false);
    expect(await screen.findByText("Off: searches look through the folders each time.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
  });

  it("asks for a pass with Update", async () => {
    vi.spyOn(filesApi, "index").mockResolvedValue(ready);
    const refresh = vi.spyOn(filesApi, "refreshIndex").mockResolvedValue(undefined);
    render(<IndexGroup />);
    const update = await screen.findByRole("button", { name: "Update" });
    await act(async () => fireEvent.click(update));
    expect(refresh).toHaveBeenCalledOnce();
  });

  it("stays hidden for members, who may not see the index", async () => {
    const forbidden = vi.spyOn(filesApi, "index").mockRejectedValue(new ApiError(403, "forbidden", "forbidden"));
    const { container } = render(<IndexGroup />);
    await vi.waitFor(() => expect(forbidden).toHaveBeenCalled());
    await vi.waitFor(() => expect(container.textContent).toBe(""));
  });
});
