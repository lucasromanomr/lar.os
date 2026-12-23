// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { approvalsMock, resetApprovalsMock } from "@/api/mocks/approvals";
import { ApprovalPrompt } from "./ApprovalPrompt";

const sent: string[] = [];

beforeEach(() => {
  resetApprovalsMock();
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    const parsed = new URL(url, "http://lar.test");
    if (method !== "GET") sent.push(`${method} ${parsed.pathname}`);
    return Promise.resolve(approvalsMock(method, parsed, undefined) ?? Response.error());
  });
});

afterEach(() => {
  sent.length = 0;
  setTransport(() => Promise.reject(new Error("no network in tests")));
});

describe("ApprovalPrompt", () => {
  it("asks about the waiting request and allows it", async () => {
    render(<ApprovalPrompt />);
    expect(await screen.findByText("Claude Desktop asks to")).toBeTruthy();
    expect(screen.getByText("Uninstall jellyfin and delete its data")).toBeTruthy();
    expect(screen.getByText("DELETE /api/v1/apps/jellyfin?deleteData=true")).toBeTruthy();
    fireEvent.click(screen.getByText("Allow"));
    await waitFor(() => expect(screen.queryByText("Claude Desktop asks to")).toBeNull());
    expect(sent).toEqual(["POST /api/v1/account/approvals/3/approve"]);
  });

  it("puts a request off without answering it", async () => {
    render(<ApprovalPrompt />);
    fireEvent.click(await screen.findByText("Later"));
    await waitFor(() => expect(screen.queryByText("Claude Desktop asks to")).toBeNull());
    expect(sent).toEqual([]);
  });

  it("shows the redacted preview and keeps the file name in the prompt", async () => {
    setTransport(() => Promise.resolve(Response.json([{
      id: 1, tokenId: 2, tokenName: "Office automation", status: "pending",
      method: "PUT", path: "/api/v1/files/text?path=Notes%2Fconfig.json&token=[hidden]", body: "[hidden]",
      createdAt: new Date().toISOString(), decidedAt: null,
    }])));
    render(<ApprovalPrompt />);
    expect(await screen.findByText("Save text file Notes/config.json")).toBeTruthy();
    expect(screen.getByText("[hidden]")).toBeTruthy();
    expect(screen.getByText("Some values are hidden.")).toBeTruthy();
    expect(screen.getByText("PUT /api/v1/files/text?path=Notes%2Fconfig.json&token=[hidden]")).toBeTruthy();
  });

  it("keeps a long preview whole in a keyboard-focusable region", async () => {
    const body = `${"x".repeat(450)}\nprivileged: true`;
    setTransport(() => Promise.resolve(Response.json([{
      id: 1, tokenId: 2, tokenName: "Office automation", status: "pending",
      method: "PUT", path: "/api/v1/apps/photo/compose?token=[hidden]", body,
      createdAt: new Date().toISOString(), decidedAt: null,
    }])));
    render(<ApprovalPrompt />);
    const preview = await screen.findByRole("region", { name: "Request preview" });
    expect(preview.textContent).toContain(body);
    expect(preview.tabIndex).toBe(0);
    preview.focus();
    expect(document.activeElement).toBe(preview);
    expect(screen.getByText("Some values are hidden.")).toBeTruthy();
  });
});
