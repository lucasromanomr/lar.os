// @vitest-environment happy-dom
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { JobDto } from "@/api/appJobs";
import type { NotificationDto } from "@/api/generated/NotificationDto";
import type { UpdateOutcomeDto } from "@/api/generated/UpdateOutcomeDto";
import { queuedJob } from "@/lib/appJobs/queued";
import { UpdateProgressContext } from "@/lib/updateProgress/context";
import { ActivityContext } from "./context";
import { useActivity } from "./useActivity";

const feed = vi.hoisted(() => ({
  listeners: new Set<() => void>(),
  jobs: new Map<string, JobDto>(),
}));

vi.mock("@/lib/appJobs/appEvents", () => ({
  subscribe: (callback: () => void) => {
    feed.listeners.add(callback);
    return () => feed.listeners.delete(callback);
  },
  snapshot: () => feed,
}));

const refresh = vi.fn(async () => {});
const job = queuedJob({ jobId: 10, appId: "notes" }, "install", { name: "Notes" });
const event = (id: number, code = "ups_on_battery"): NotificationDto => ({
  id, code, category: "system", level: "warning", params: {}, createdAt: "", message: "", read: false,
});

function publish(value: JobDto) {
  feed.jobs.set(value.appId, value);
  for (const notify of feed.listeners) notify();
}

function Probe() {
  return <output>{useActivity()?.key}</output>;
}

type Props = { items?: NotificationDto[]; open?: boolean; outcome?: UpdateOutcomeDto };

function TestCenter({ items = [], open = false, outcome }: Props) {
  const update = { hasAttempt: !!outcome, startedAt: "test", open, outcome, running: outcome === "running", show: vi.fn(), follow: vi.fn() };
  const model = { page: { items, unread: items.length }, refresh, markRead: vi.fn(), markAllRead: vi.fn(), remove: vi.fn(), clear: vi.fn() };
  return (
    <UpdateProgressContext value={update}>
      <ActivityContext value={{ model, viewLog: vi.fn() }}><Probe /></ActivityContext>
    </UpdateProgressContext>
  );
}

afterEach(() => {
  cleanup();
  feed.jobs.clear();
  refresh.mockClear();
  vi.useRealTimers();
});

describe("activity", () => {
  it("ignores old results, observes even a rapid transition and coalesces refreshes", () => {
    vi.useFakeTimers();
    publish({ ...job, id: 9, phase: "done" });
    render(<TestCenter />);
    expect(screen.getByRole("status").textContent).toBe("");
    act(() => {
      publish(job);
      publish({ ...job, phase: "done" });
      publish({ ...job, id: 11 });
      publish({ ...job, id: 11, phase: "failed" });
    });
    expect(screen.getByRole("status").textContent).toBe("job-11-true");
    vi.advanceTimersByTime(700);
    expect(refresh).toHaveBeenCalledOnce();
    act(() => {
      publish({ ...job, id: 11, phase: "pulling" });
      publish({ ...job, id: 11, phase: "failed" });
    });
    vi.advanceTimersByTime(700);
    expect(refresh).toHaveBeenCalledOnce();
  });

  it("keeps active jobs visible on reconnect, without repeating them on each tick", () => {
    publish(job);
    const view = render(<TestCenter items={[event(4)]} />);
    expect(screen.getByRole("status").textContent).toBe("job-10-false");
    view.rerender(<TestCenter items={[event(5)]} />);
    act(() => publish({ ...job, phase: "pulling", progress: 0.6 }));
    expect(screen.getByRole("status").textContent).toBe("alert-5");
  });

  it("does not repeat the first page, server job history, read rows or stale rows after Clear", () => {
    const view = render(<TestCenter items={[event(3)]} />);
    view.rerender(<TestCenter items={[event(4, "app_job_installed"), event(3)]} />);
    view.rerender(<TestCenter items={[{ ...event(5), read: true }]} />);
    view.rerender(<TestCenter items={[]} />);
    view.rerender(<TestCenter items={[event(3)]} />);
    expect(screen.getByRole("status").textContent).toBe("");
    view.rerender(<TestCenter items={[event(7, "app_job_failed"), event(6)]} />);
    expect(screen.getByRole("status").textContent).toBe("alert-6");
  });

  it("follows an update after its sheet closes and skips results from before sign-in", () => {
    const view = render(<TestCenter outcome="succeeded" />);
    view.rerender(<TestCenter outcome="running" open />);
    expect(screen.getByRole("status").textContent).toBe("");
    view.rerender(<TestCenter outcome="running" />);
    expect(screen.getByRole("status").textContent).toBe("update-test-running");
    view.rerender(<TestCenter outcome="rolled_back" />);
    expect(screen.getByRole("status").textContent).toBe("update-test-rolled_back");
    view.rerender(<TestCenter outcome="rolled_back" open />);
    expect(screen.getByRole("status").textContent).toBe("");
  });

  it("tears down the previous account's timers, listeners and baseline", () => {
    vi.useFakeTimers();
    const view = render(<TestCenter key="owner" />);
    act(() => {
      publish(job);
      publish({ ...job, phase: "failed" });
    });
    view.rerender(<TestCenter key="other" items={[event(90)]} />);
    vi.advanceTimersByTime(700);
    expect(refresh).not.toHaveBeenCalled();
    expect(screen.getByRole("status").textContent).toBe("");
    expect(feed.listeners.size).toBe(1);
    view.unmount();
    expect(feed.listeners.size).toBe(0);
  });
});
