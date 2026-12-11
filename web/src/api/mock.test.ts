// @vitest-environment happy-dom
import { afterEach, expect, it } from "vitest";
import { mockFetch } from "./mock";

afterEach(() => sessionStorage.clear());

it("stores only the demo session flag when setting up a mock account", async () => {
  const login = await mockFetch("/api/v1/auth/setup", {
    method: "POST",
    body: JSON.stringify({ username: "demo-owner", password: "demo-password" }),
  });
  expect(login.status).toBe(201);
  expect(sessionStorage.getItem("lar.mock.user")).toBe("signed-in");

  const status = await mockFetch("/api/v1/auth/status");
  expect(await status.json()).toEqual({ setupRequired: false, user: { username: "demo-owner", role: "admin" } });
});
