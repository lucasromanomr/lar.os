// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ShareResult } from "./ShareResult";

const url = "https://lar.test/s/opaque";
const shareButton = () => screen.getByRole("button", { name: "Share link…" });

describe("Sharing a new public link", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("sends only the public URL after a click and keeps it visible on cancellation", async () => {
    const share = vi.fn().mockRejectedValue(new DOMException("Cancelled", "AbortError"));
    vi.stubGlobal("navigator", { share });
    render(<ShareResult url={url} />);
    expect(share).not.toHaveBeenCalled();
    fireEvent.click(shareButton());
    expect(share).toHaveBeenCalledWith({ url });
    await waitFor(() => expect(shareButton().hasAttribute("disabled")).toBe(false));
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByDisplayValue(url)).toBeTruthy();
  });

  it("offers copying when the system sheet fails", async () => {
    const share = vi.fn().mockRejectedValue(new Error("blocked"));
    const writeText = vi.fn().mockResolvedValue(undefined);
    vi.stubGlobal("navigator", { share, clipboard: { writeText } });
    render(<ShareResult url={url} />);
    fireEvent.click(shareButton());
    expect(await screen.findByRole("alert")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    expect(await screen.findByRole("button", { name: "Copied" })).toBeTruthy();
    expect(writeText).toHaveBeenCalledWith(url);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("keeps the copy action alone when this browser cannot share the link", () => {
    vi.stubGlobal("navigator", { share: vi.fn(), canShare: () => false });
    render(<ShareResult url={url} />);
    expect(screen.queryByRole("button", { name: "Share link…" })).toBeNull();
    expect(screen.getByRole("button", { name: "Copy" })).toBeTruthy();
  });
});
