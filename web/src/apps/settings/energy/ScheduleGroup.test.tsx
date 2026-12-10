// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import type { ScheduleDto } from "@/api/generated/ScheduleDto";
import { ScheduleGroup } from "./ScheduleGroup";

const DAILY: ScheduleDto = { enabled: true, action: "restart", repeat: "daily", weekday: null, time: "04:00", nextRun: null, utcOffset: 0 };

function json(body: unknown) {
  return new Response(JSON.stringify(body), { status: 200, headers: { "Content-Type": "application/json" } });
}

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

/** Answers GET at once and keeps every PUT waiting until the test answers it. */
function fakeServer() {
  const puts: Array<{ body: Record<string, unknown>; answer: () => void }> = [];
  setTransport((_url, init) => {
    if (init?.method !== "PUT") return Promise.resolve(json(DAILY));
    const body = JSON.parse(String(init.body)) as Record<string, unknown>;
    return new Promise((resolve) => puts.push({ body, answer: () => resolve(json({ ...DAILY, ...body, weekday: null })) }));
  });
  return puts;
}

describe("ScheduleGroup", () => {
  it("sends one change at a time and ends on the newest", async () => {
    const puts = fakeServer();
    render(<ScheduleGroup />);
    fireEvent.click(await screen.findByRole("radio", { name: "Weekly" }));
    fireEvent.click(screen.getByRole("radio", { name: "Off" }));
    await waitFor(() => expect(puts).toHaveLength(1));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(puts).toHaveLength(1); // "Off" waits for the first answer
    expect(puts[0]?.body).toMatchObject({ enabled: true, repeat: "weekly" });
    puts[0]?.answer();
    await waitFor(() => expect(puts).toHaveLength(2));
    expect(puts[1]?.body).toMatchObject({ enabled: false });
    puts[1]?.answer();
    await waitFor(() => expect(screen.getByRole("radio", { name: "Off" }).getAttribute("aria-checked")).toBe("true"));
  });

  it("turns the schedule off with the saved time when the field was cleared", async () => {
    const puts = fakeServer();
    render(<ScheduleGroup />);
    const time = await screen.findByLabelText("Time");
    fireEvent.change(time, { target: { value: "" } });
    expect(puts).toHaveLength(0);
    fireEvent.click(screen.getByRole("radio", { name: "Off" }));
    await waitFor(() => expect(puts).toHaveLength(1));
    expect(puts[0]?.body).toMatchObject({ enabled: false, time: "04:00" });
  });
});
