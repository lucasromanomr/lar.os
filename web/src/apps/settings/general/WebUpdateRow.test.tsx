// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import { updatesApi } from "@/api/updates";
import { WebUpdateRow } from "./WebUpdateRow";

afterEach(() => vi.restoreAllMocks());

describe("WebUpdateRow", () => {
  it("installs only the offered revision and lets the owner reload later", async () => {
    const call = vi.spyOn(updatesApi, "switchWeb").mockResolvedValue(4);
    const onChange = vi.fn();
    render(<WebUpdateRow web={{ current: 0, available: 4 }} disabled={false} onChange={onChange} />);
    expect(screen.queryByText("Restore original")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Update to r4" }));
    expect(await screen.findByText("Reload page")).toBeTruthy();
    expect(call).toHaveBeenCalledWith(4);
    expect(onChange).toHaveBeenCalledOnce();
  });

  it("restores revision zero and reports errors without reloading", async () => {
    const call = vi.spyOn(updatesApi, "switchWeb").mockRejectedValue(new ApiError(409, "update_checksum_mismatch", "internal"));
    render(<WebUpdateRow web={{ current: 4, available: null }} disabled={false} onChange={vi.fn()} />);
    fireEvent.click(screen.getByText("Restore original"));
    expect((await screen.findByRole("alert")).textContent).toContain("damaged");
    expect(call).toHaveBeenCalledWith(0);
    expect(screen.queryByText("Reload page")).toBeNull();
  });
});
