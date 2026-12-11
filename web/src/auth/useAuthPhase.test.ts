// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { notifyUnauthorized, setTransport } from "@/api/client";
import type { AuthUser } from "@/api/contracts";
import { storeStep, storedStep } from "@/welcome/steps";
import { useAuthPhase } from "./useAuthPhase";

const user: AuthUser = { username: "lucas", role: "admin" };
type Answer = { status: number; body?: unknown };

/** Fake server: answers each path from `routes`, recording the calls. */
function serve(routes: Record<string, Answer | Error>) {
  const calls: string[] = [];
  setTransport(async (input) => {
    calls.push(input);
    const answer = routes[input];
    if (!answer) throw new Error(`unexpected ${input}`);
    if (answer instanceof Error) throw answer;
    return new Response(answer.body === undefined ? null : JSON.stringify(answer.body), { status: answer.status });
  });
  return calls;
}

const status = (body: unknown): Answer => ({ status: 200, body });

afterEach(() => {
  storeStep(null);
  vi.restoreAllMocks();
});

describe("useAuthPhase", () => {
  it("asks for the first account when setup is required", async () => {
    serve({ "/api/v1/auth/status": status({ setupRequired: true, user: null }) });
    const { result } = renderHook(() => useAuthPhase());
    expect(result.current.phase.kind).toBe("loading");
    await waitFor(() => expect(result.current.phase.kind).toBe("setup"));
  });

  it("shows sign-in without a session and the desktop with one", async () => {
    serve({ "/api/v1/auth/status": status({ setupRequired: false, user: null }) });
    const signin = renderHook(() => useAuthPhase());
    await waitFor(() => expect(signin.result.current.phase.kind).toBe("signin"));
    serve({ "/api/v1/auth/status": status({ setupRequired: false, user }) });
    const ready = renderHook(() => useAuthPhase());
    await waitFor(() => expect(ready.result.current.phase).toEqual({ kind: "ready", user }));
  });

  it("resumes a first-run wizard left half-way by a reload", async () => {
    storeStep("language");
    serve({ "/api/v1/auth/status": status({ setupRequired: false, user }) });
    const { result } = renderHook(() => useAuthPhase());
    await waitFor(() => expect(result.current.phase).toEqual({ kind: "welcome", user }));
  });

  it("reports an unreachable server and retries on demand", async () => {
    serve({ "/api/v1/auth/status": new TypeError("Failed to fetch") });
    const { result } = renderHook(() => useAuthPhase());
    await waitFor(() => expect(result.current.phase.kind).toBe("error"));
    serve({ "/api/v1/auth/status": status({ setupRequired: false, user: null }) });
    act(() => result.current.retry());
    expect(result.current.phase.kind).toBe("loading");
    await waitFor(() => expect(result.current.phase.kind).toBe("signin"));
  });

  it("a normal sign-in drops a wizard step left by an expired session", async () => {
    serve({ "/api/v1/auth/status": status({ setupRequired: false, user: null }) });
    const { result } = renderHook(() => useAuthPhase());
    await waitFor(() => expect(result.current.phase.kind).toBe("signin"));
    storeStep("language");
    act(() => result.current.signedIn(user));
    expect(result.current.phase).toEqual({ kind: "ready", user });
    expect(storedStep()).toBeNull();
  });

  it("a new account runs the wizard before the desktop", async () => {
    serve({ "/api/v1/auth/status": status({ setupRequired: true, user: null }) });
    const { result } = renderHook(() => useAuthPhase());
    await waitFor(() => expect(result.current.phase.kind).toBe("setup"));
    act(() => result.current.created(user));
    expect(result.current.phase).toEqual({ kind: "welcome", user });
    expect(storedStep()).toBe("language");
    act(() => result.current.welcomed(user));
    expect(result.current.phase).toEqual({ kind: "ready", user });
  });

  it("goes back to sign-in when any call finds the session expired", async () => {
    serve({ "/api/v1/auth/status": status({ setupRequired: false, user }) });
    const { result } = renderHook(() => useAuthPhase());
    await waitFor(() => expect(result.current.phase.kind).toBe("ready"));
    act(() => notifyUnauthorized());
    expect(result.current.phase.kind).toBe("signin");
  });

  it("signs out only when the server confirms or the session was already gone", async () => {
    serve({ "/api/v1/auth/status": status({ setupRequired: false, user }), "/api/v1/auth/logout": { status: 204 } });
    const ok = renderHook(() => useAuthPhase());
    await waitFor(() => expect(ok.result.current.phase.kind).toBe("ready"));
    act(() => ok.result.current.signOut());
    await waitFor(() => expect(ok.result.current.phase.kind).toBe("signin"));

    serve({ "/api/v1/auth/status": status({ setupRequired: false, user }), "/api/v1/auth/logout": { status: 401, body: { code: "unauthorized" } } });
    const gone = renderHook(() => useAuthPhase());
    await waitFor(() => expect(gone.result.current.phase.kind).toBe("ready"));
    act(() => gone.result.current.signOut());
    await waitFor(() => expect(gone.result.current.phase.kind).toBe("signin"));

    serve({ "/api/v1/auth/status": status({ setupRequired: false, user }), "/api/v1/auth/logout": { status: 502 } });
    const down = renderHook(() => useAuthPhase());
    await waitFor(() => expect(down.result.current.phase.kind).toBe("ready"));
    act(() => down.result.current.signOut());
    await waitFor(() => expect(down.result.current.phase.kind).toBe("error"));
  });
});
