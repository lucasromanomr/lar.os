// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { apiTokensMock, resetApiTokensMock } from "@/api/mocks/apiTokens";
import { approvalsMock, resetApprovalsMock } from "@/api/mocks/approvals";
import { ApiPage } from "./ApiPage";
import { RequestsGroup } from "./RequestsGroup";

const sent: Array<{ method: string; path: string; body: unknown }> = [];

beforeEach(() => {
  resetApiTokensMock();
  resetApprovalsMock();
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    const body = typeof init?.body === "string" ? JSON.parse(init.body) : undefined;
    const parsed = new URL(url, "http://lar.test");
    if (method !== "GET") sent.push({ method, path: parsed.pathname, body });
    const answer = approvalsMock(method, parsed, body) ?? apiTokensMock(method, parsed, body);
    return Promise.resolve(answer ?? Response.error());
  });
});

afterEach(() => {
  sent.length = 0;
  setTransport(() => Promise.reject(new Error("no network in tests")));
});

describe("Agents & API requests and options", () => {
  it("lists what tokens asked and denies a waiting request", async () => {
    render(<ApiPage />);
    const waiting = await screen.findByText("Uninstall jellyfin and delete its data");
    expect(screen.getByText("Restart the server")).toBeTruthy();
    expect(screen.getByText("Change network settings")).toBeTruthy();
    const row = waiting.closest("li");
    if (!row) throw new Error("no row");
    fireEvent.click(within(row).getByText("Deny"));
    await waitFor(() => expect(within(row).queryByText("Deny")).toBeNull());
    expect(sent).toEqual([{ method: "POST", path: "/api/v1/account/approvals/3/deny", body: undefined }]);
  });

  it("turns on asking before every change for a token that acts", async () => {
    render(<ApiPage />);
    fireEvent.click(await screen.findByText("Claude Desktop"));
    fireEvent.click(await screen.findByRole("switch", { name: "Ask before every change" }));
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toEqual({ method: "PATCH", path: "/api/v1/account/api-tokens/2", body: { simulate: false, confirmAll: true, skipApproval: false } });
    fireEvent.click(screen.getByText("Close"));
    expect(await screen.findByText("Read and act · asks first · expires in 87 days")).toBeTruthy();
  });

  it("lists current redacted previews and earlier approvals with no body", async () => {
    const createdAt = new Date().toISOString();
    const base = { tokenId: 2, tokenName: "Office automation", method: "POST", path: "/api/v1/apps/install", createdAt };
    setTransport(() => Promise.resolve(Response.json([
      { ...base, id: 2, status: "pending", decidedAt: null, body: '{"storeId":"photos","env":[{"name":"COLOR","value":"[hidden]"}]}' },
      { ...base, id: 1, status: "used", decidedAt: createdAt, body: null },
    ])));
    render(<RequestsGroup />);
    expect(await screen.findByText("Install photos")).toBeTruthy();
    expect(screen.getByText("Change apps settings")).toBeTruthy();
    expect(screen.queryByText("[hidden]")).toBeNull();
  });
});
