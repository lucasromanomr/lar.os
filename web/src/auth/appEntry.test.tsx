// @vitest-environment happy-dom
import { render, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "@/App";
import { api } from "@/api/client";
import { appEntryUrl } from "./appEntry";

afterEach(() => {
  vi.restoreAllMocks();
  window.history.replaceState(null, "", "/");
});

it("only the sign-in page of an app leads back to the server", () => {
  expect(appEntryUrl({ pathname: "/open-app", search: "?host=a.example.com" })).toBe(
    "/api/v1/auth/app-entry?host=a.example.com",
  );
  expect(appEntryUrl({ pathname: "/open-app", search: "" })).toBeNull();
  expect(appEntryUrl({ pathname: "/", search: "?host=a.example.com" })).toBeNull();
});

it("waits for a session before opening the app", async () => {
  window.history.replaceState(null, "", "/open-app?host=a.example.com");
  const replace = vi.spyOn(window.location, "replace").mockImplementation(() => {});
  const status = vi.spyOn(api, "authStatus").mockResolvedValue({ setupRequired: false, user: null });
  const signedOut = render(<App />);
  await waitFor(() => expect(signedOut.container.querySelector("form")).not.toBeNull());
  expect(replace).not.toHaveBeenCalled();
  signedOut.unmount();

  status.mockResolvedValue({ setupRequired: false, user: { username: "ana", role: "admin" } });
  render(<App />);
  await waitFor(() => expect(replace).toHaveBeenCalledWith("/api/v1/auth/app-entry?host=a.example.com"));
});
