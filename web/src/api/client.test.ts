import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, api, request, setTransport, setUnauthorizedHandler, subscribeMetrics } from "./client";
import type { SystemMetrics } from "./contracts";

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

  it("ignores an unauthorized response from a canceled request", async () => {
    const handler = vi.fn();
    const controller = new AbortController();
    const reply = new Response(null, { status: 401 });
    vi.spyOn(reply, "json").mockImplementation(async () => {
      controller.abort();
      return { code: "unauthorized" };
    });
    setUnauthorizedHandler(handler);
    setTransport(async () => reply);

    await expect(request("GET", "/v1/apps", undefined, controller.signal)).rejects.toMatchObject({ status: 401 });
    expect(handler).not.toHaveBeenCalled();
  });

  it("leaves a wrong password to the sign-in form", async () => {
    const handler = vi.fn();
    setUnauthorizedHandler(handler);
    setTransport(respond(401, { error: "invalid credentials", code: "unauthorized" }));
    await expect(api.login({ username: "a", password: "b" })).rejects.toMatchObject({ status: 401 });
    expect(handler).not.toHaveBeenCalled();
  });
});

describe("subscribeMetrics", () => {
  const metrics = { cpuPercent: 12 } as unknown as SystemMetrics;

  /** Stand-in for EventSource that the test drives by hand. */
  class FakeSource {
    static last: FakeSource;
    closed = false;
    onerror: (() => void) | null = null;
    onopen: (() => void) | null = null;
    listeners = new Map<string, (event: MessageEvent<string>) => void>();
    constructor(readonly url: string) {
      FakeSource.last = this;
    }
    addEventListener(type: string, listener: (event: MessageEvent<string>) => void) {
      this.listeners.set(type, listener);
    }
    close() {
      this.closed = true;
    }
  }

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it("reads the live stream while it works", () => {
    vi.stubGlobal("EventSource", FakeSource);
    const onMetrics = vi.fn();
    const stop = subscribeMetrics(onMetrics);
    expect(FakeSource.last.url).toBe("/api/v1/system/stream");
    FakeSource.last.listeners.get("metrics")?.(new MessageEvent("metrics", { data: JSON.stringify(metrics) }));
    expect(onMetrics).toHaveBeenCalledWith(metrics);
    stop();
    expect(FakeSource.last.closed).toBe(true);
  });

  it("falls back to polling every 3 s when the stream breaks, and reports failed polls", async () => {
    vi.useFakeTimers();
    vi.stubGlobal("EventSource", FakeSource);
    const transport = vi.fn(async () => new Response(JSON.stringify(metrics), { status: 200 }));
    setTransport(transport);
    const onMetrics = vi.fn();
    const onFailure = vi.fn();
    const stop = subscribeMetrics(onMetrics, onFailure);
    FakeSource.last.onerror?.();
    expect(FakeSource.last.closed).toBe(true);
    await vi.advanceTimersByTimeAsync(0);
    expect(onMetrics).toHaveBeenCalledWith(metrics);
    transport.mockImplementation(async () => new Response(null, { status: 503 }));
    expect(onFailure).toHaveBeenCalledOnce();
    await vi.advanceTimersByTimeAsync(3000);
    expect(onFailure).toHaveBeenCalledTimes(2);
    stop();
    await vi.advanceTimersByTimeAsync(9000);
    expect(transport).toHaveBeenCalledTimes(2);
  });

  it("reopens the stream with backoff and stops polling once it is back", async () => {
    vi.useFakeTimers();
    vi.stubGlobal("EventSource", FakeSource);
    const transport = vi.fn(async () => new Response(JSON.stringify(metrics), { status: 200 }));
    setTransport(transport);
    const stop = subscribeMetrics(vi.fn());
    const first = FakeSource.last;
    first.onerror?.();
    await vi.advanceTimersByTimeAsync(5000);
    expect(FakeSource.last).not.toBe(first);
    FakeSource.last.onopen?.();
    const polls = transport.mock.calls.length;
    await vi.advanceTimersByTimeAsync(9000);
    expect(transport).toHaveBeenCalledTimes(polls);
    stop();
    expect(FakeSource.last.closed).toBe(true);
  });

  it("polls straight away where there is no EventSource", async () => {
    vi.useFakeTimers();
    vi.stubGlobal("EventSource", undefined);
    setTransport(vi.fn(async () => new Response(JSON.stringify(metrics), { status: 200 })));
    const onMetrics = vi.fn();
    const stop = subscribeMetrics(onMetrics);
    await vi.advanceTimersByTimeAsync(0);
    expect(onMetrics).toHaveBeenCalledOnce();
    stop();
  });
});
