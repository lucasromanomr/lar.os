// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import type { UserDto } from "@/api/generated/UserDto";
import { filesMock } from "@/api/mocks/files";
import { resetSharedFoldersMock, sharedFoldersMock } from "@/api/mocks/sharedFolders";
import { SharedFoldersDialog } from "./SharedFoldersDialog";

const ana = { id: 2, username: "ana", displayName: "Ana", role: "member", avatarUpdatedAt: null, createdAt: "2026-12-11T00:00:00Z" } as unknown as UserDto;
let saved: unknown = null;

beforeEach(() => {
  resetSharedFoldersMock();
  saved = null;
  setTransport((url, init) => {
    const method = init?.method ?? "GET";
    const body = typeof init?.body === "string" ? JSON.parse(init.body) : undefined;
    if (method === "PUT") saved = body;
    const parsed = new URL(url, "http://lar.test");
    return Promise.resolve(sharedFoldersMock(method, parsed, body) ?? filesMock(method, parsed, body) ?? Response.error());
  });
});

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("SharedFoldersDialog", () => {
  it("lists the shared folders, adds one read only and saves the new access", async () => {
    let closed = false;
    render(<SharedFoldersDialog user={ana} onClose={() => (closed = true)} />);
    const media = await screen.findByLabelText("Access to Media");
    expect((media as HTMLSelectElement).value).toBe("read");
    fireEvent.change(media, { target: { value: "write" } });
    fireEvent.click(await screen.findByRole("button", { name: "Media" }));
    expect((await screen.findByRole("button", { name: "Share “Media”" })).hasAttribute("disabled")).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Morning Light" }));
    fireEvent.click(await screen.findByRole("button", { name: "Share “Morning Light”" }));
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(closed).toBe(true));
    expect(saved).toEqual({ folders: [{ path: "Media", writable: true }, { path: "Media/Morning Light", writable: false }] });
  });

  it("removes a folder", async () => {
    render(<SharedFoldersDialog user={ana} onClose={() => undefined} />);
    fireEvent.click(await screen.findByRole("button", { name: "Stop sharing Media" }));
    expect(screen.getByText("No folders shared yet.")).toBeTruthy();
  });
});
