// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";
import { useUpdates } from "./useUpdates";

const IDLE: UpdateStatusDto = {
  enabled: true, currentVersion: "0.1.0", channel: "stable", latest: null, updateAvailable: false, autoInstall: false,
  lastCheckedAt: null, state: "idle", progress: null, errorCode: null, retryAt: null,
};

function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });
}

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("useUpdates", () => {
  it("reloads the status after a refused press and keeps its message", async () => {
    let reads = 0;
    setTransport((_url, init) => {
      if (init?.method === "POST") return Promise.resolve(json(409, { error: "busy", code: "update_in_progress" }));
      reads += 1;
      return Promise.resolve(json(200, IDLE));
    });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.status).toEqual(IDLE));
    act(() => result.current.install());
    await waitFor(() => expect(result.current.error).toBe("An update is already being installed."));
    await waitFor(() => expect(reads).toBe(2));
    expect(result.current.busy).toBeNull();
  });

  it("reads again while downloading and stops once idle", async () => {
    const answers: UpdateStatusDto[] = [{ ...IDLE, state: "downloading", progress: 0.5 }, IDLE];
    let reads = 0;
    setTransport(() => {
      const answer = answers[Math.min(reads, answers.length - 1)];
      reads += 1;
      return Promise.resolve(json(200, answer));
    });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.status?.state).toBe("downloading"));
    await waitFor(() => expect(result.current.status?.state).toBe("idle"), { timeout: 2500 });
    await new Promise((resolve) => setTimeout(resolve, 1200));
    expect(reads).toBe(2);
  });
});
