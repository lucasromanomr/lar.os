// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { apiTokensMock, resetApiTokensMock } from "@/api/mocks/apiTokens";
import { ApiPage } from "./ApiPage";

const sent: Array<{ method: string; path: string; body: unknown }> = [];

beforeEach(() => {
  resetApiTokensMock();
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    const body = typeof init?.body === "string" ? JSON.parse(init.body) : undefined;
    const parsed = new URL(url, "http://lar.test");
    if (method !== "GET") sent.push({ method, path: parsed.pathname, body });
    return Promise.resolve(apiTokensMock(method, parsed, body) ?? Response.error());
  });
});

afterEach(() => {
  sent.length = 0;
  setTransport(() => Promise.reject(new Error("no network in tests")));
});

describe("ApiPage", () => {
  it("lists tokens with what they may do", async () => {
    render(<ApiPage />);
    expect(await screen.findByText("Claude Desktop")).toBeTruthy();
    expect(screen.getByText("Read and act · expires in 87 days")).toBeTruthy();
    expect(screen.getByText("used 2 hours ago · …Q7xk")).toBeTruthy();
    expect(screen.getByText("Read only · never expires")).toBeTruthy();
    expect(screen.getByText("never used · …m2Pz")).toBeTruthy();
    expect(screen.getByText("http://localhost:3000/api/v1/mcp")).toBeTruthy();
  });

  it("makes a token and shows its secret once", async () => {
    render(<ApiPage />);
    await screen.findByText("Claude Desktop");
    fireEvent.click(screen.getByText("New token"));
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByRole("textbox", { name: "Name" }), { target: { value: "n8n" } });
    fireEvent.click(within(dialog).getByRole("radio", { name: "Read and act" }));
    fireEvent.change(within(dialog).getByRole("combobox", { name: "Expires" }), { target: { value: "30" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Create token" }));
    await waitFor(() => expect(sent).toContainEqual({ method: "POST", path: "/api/v1/account/api-tokens", body: { name: "n8n", scope: "act", days: 30, simulate: false, confirmAll: false, skipApproval: false } }));
    expect((await within(dialog).findByLabelText("Token")).textContent).toMatch(/^lar_mock003/);
    expect(screen.getByText("n8n")).toBeTruthy();
  });

  it("revokes a token after asking", async () => {
    render(<ApiPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Revoke Home Assistant" }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Revoke" }));
    await waitFor(() => expect(sent).toContainEqual({ method: "DELETE", path: "/api/v1/account/api-tokens/1", body: undefined }));
    await waitFor(() => expect(screen.queryByText("Home Assistant")).toBeNull());
  });
});
