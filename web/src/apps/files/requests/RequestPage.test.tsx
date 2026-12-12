// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import { requestGuestApi } from "@/api/fileRequests";
import { reachability, sendFailure } from "./options";
import { RequestPage } from "./RequestPage";

const token = "a".repeat(43);
const limits = { perFile: 3, expiresAt: 1_999_999_999 };
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("Upload-only page", () => {
  it("keeps the capability out of URLs and sends only the chosen files", async () => {
    const fetch = vi.fn().mockResolvedValueOnce(Response.json(limits))
      .mockResolvedValueOnce(new Response(null, { status: 204 }));
    vi.stubGlobal("fetch", fetch);
    render(<RequestPage token={token} />);
    expect(await screen.findByText("Send files privately")).toBeTruthy();
    expect(screen.queryByRole("link")).toBeNull();
    const file = new File(["ab"], "x.txt");
    const tooBig = new File(["abcd"], "y.txt");
    fireEvent.change(screen.getByLabelText("Choose files"), { target: { files: [file, tooBig] } });
    expect(screen.getByText(/nonempty file up to 3 B/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Send files" }));
    expect(await screen.findByText("Sent")).toBeTruthy();
    expect(fetch).toHaveBeenCalledTimes(2);
    for (const [url, options] of fetch.mock.calls) {
      expect(url).toBe("/api/public/file-requests");
      expect(options.headers.get("X-Request-Token")).toBe(token);
      expect(options.redirect).toBe("error");
      expect(options.credentials).toBe("omit");
    }
    expect(fetch.mock.calls[1]?.[1].body).toBe(file);
    expect(fetch.mock.calls[1]?.[1].headers.get("X-File-Name")).toBe("eC50eHQ");
  });

  it("does not offer a picker for expired, malformed or revoked links", async () => {
    const preview = vi.spyOn(requestGuestApi, "preview").mockRejectedValue(new ApiError(404, "not_found", "gone"));
    const view = render(<RequestPage token="bad" />);
    expect(preview).not.toHaveBeenCalled();
    view.rerender(<RequestPage token={token} />);
    expect(await screen.findByText(/expired, was revoked/)).toBeTruthy();
    expect(screen.queryByText("Choose files")).toBeNull();
    expect(preview).toHaveBeenCalledOnce();
  });

  it("translates temporary failures and hides internal errors", () => {
    expect(sendFailure(new ApiError(409, "", ""))).toMatch(/remaining space/);
    expect(sendFailure(new ApiError(429, "", ""))).toMatch(/Too many/);
    expect(sendFailure(new Error("secret"))).not.toContain("secret");
  });

  it("distinguishes loopback from LAN addresses without promising remote access", () => {
    expect(reachability("127.0.0.1")).toMatch(/only on this device/);
    for (const host of ["nas", "nas.local", "192.168.1.5", "172.16.2.1", "[fd01::1]"]) {
      expect(reachability(host)).toMatch(/local address/);
    }
    expect(reachability("files.example.org")).toMatch(/need access/);
  });
});
