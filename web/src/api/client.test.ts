import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, api, request, setTransport, setUnauthorizedHandler } from "./client";

function respond(status: number, body?: unknown) {
  return vi.fn(async () =>
    body === undefined
      ? new Response(null, { status })
      : new Response(typeof body === "string" ? body : JSON.stringify(body), { status }),
  );
}

afterEach(() => setUnauthorizedHandler(() => {}));

describe("request", () => {
  it("sends JSON with same-origin credentials under /api", async () => {
    const transport = respond(200, { username: "lucas" });
    setTransport(transport);
    await expect(api.login({ username: "lucas", password: "x" })).resolves.toEqual({ username: "lucas" });
    expect(transport).toHaveBeenCalledWith("/api/v1/auth/login", expect.objectContaining({
      method: "POST",
      credentials: "same-origin",
      body: JSON.stringify({ username: "lucas", password: "x" }),
    }));
  });

  it("returns undefined for 204", async () => {
    setTransport(respond(204));
    await expect(api.logout()).resolves.toBeUndefined();
  });

  it("throws ApiError with the body's code", async () => {
    setTransport(respond(429, { error: "too many attempts", code: "rate_limited" }));
    const error = await api.login({ username: "a", password: "b" }).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ status: 429, code: "rate_limited", message: "too many attempts" });
  });

  it("carries the params of a broken rule, keeping only string values", async () => {
    setTransport(respond(409, { error: "port 80 is in use", code: "app_port_in_use", params: { port: "80", bad: 1 } }));
    const error = await request("POST", "/v1/apps/install").catch((e: unknown) => e);
    expect(error).toMatchObject({ status: 409, code: "app_port_in_use", params: { port: "80" } });
    setTransport(respond(400, { error: "bad", code: "invalid" }));
    await expect(request("GET", "/v1/apps")).rejects.toMatchObject({ params: {} });
  });

  it("derives a code when the body is not JSON", async () => {
    setTransport(respond(502, "<html>bad gateway</html>"));
    await expect(request("GET", "/v1/system/summary")).rejects.toMatchObject({ status: 502, code: "http_502" });
  });

  it("maps network failures to code network", async () => {
    setTransport(vi.fn(async () => { throw new TypeError("Failed to fetch"); }));
    await expect(api.summary()).rejects.toMatchObject({ status: 0, code: "network" });
  });

  it("calls the unauthorized handler on 401 outside auth calls", async () => {
    const handler = vi.fn();
    setUnauthorizedHandler(handler);
    setTransport(respond(401, { error: "sign in", code: "unauthorized" }));
    await expect(api.summary()).rejects.toMatchObject({ code: "unauthorized" });
    expect(handler).toHaveBeenCalledOnce();
  });

  it("leaves a wrong password to the sign-in form", async () => {
    const handler = vi.fn();
    setUnauthorizedHandler(handler);
    setTransport(respond(401, { error: "invalid credentials", code: "unauthorized" }));
    await expect(api.login({ username: "a", password: "b" })).rejects.toMatchObject({ status: 401 });
    expect(handler).not.toHaveBeenCalled();
  });
});
