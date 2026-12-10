// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { settingsMock } from "@/api/mocks/settings";
import { storeStep, storedStep } from "./steps";
import { Welcome } from "./Welcome";

const patches: unknown[] = [];
setTransport(async (input, init) => {
  const body = typeof init?.body === "string" ? (JSON.parse(init.body) as unknown) : undefined;
  if (init?.method === "PATCH") patches.push(body);
  const answer = settingsMock(init?.method ?? "GET", new URL(String(input), "http://lar.test"), body);
  return answer ?? new Response(null, { status: 404 });
});

describe("Welcome", () => {
  afterEach(() => {
    storeStep(null);
    patches.length = 0;
  });

  it("walks through every step, saving as it goes", async () => {
    const onDone = vi.fn();
    render(<Welcome onDone={onDone} />);
    fireEvent.click(screen.getByRole("radio", { name: /English/ }));
    expect(await screen.findByLabelText("Server name")).toBeTruthy();
    await waitFor(() => expect(storedStep()).toBe("server"));

    fireEvent.change(screen.getByLabelText("Server name"), { target: { value: "Casa" } });
    fireEvent.change(screen.getByLabelText("Time zone"), { target: { value: "America/Sao_Paulo" } });
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Pick a look")).toBeTruthy();
    expect(patches).toContainEqual({ name: "Casa", timezone: "America/Sao_Paulo" });

    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    fireEvent.click(await screen.findByRole("button", { name: "Start using LarOS" }));
    expect(onDone).toHaveBeenCalledOnce();
    expect(storedStep()).toBeNull();
    await waitFor(() => expect(patches.at(-1)).toMatchObject({ theme: expect.any(String), accent: expect.any(String) }));
  });

  it("lets every optional step be skipped and resumes where it was", () => {
    storeStep("appearance");
    render(<Welcome onDone={vi.fn()} />);
    expect(screen.getByText("Pick a look")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Skip" }));
    expect(screen.getByText("LarOS is ready")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
  });

  it("keeps saved server settings when going back", async () => {
    storeStep("server");
    render(<Welcome onDone={vi.fn()} />);
    fireEvent.change(await screen.findByLabelText("Server name"), { target: { value: "Casa" } });
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Pick a look")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(((await screen.findByLabelText("Server name")) as HTMLInputElement).value).toBe("Casa");
  });

  it("offers Skip on the language step without saving", () => {
    render(<Welcome onDone={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Skip" }));
    expect(patches).toHaveLength(0);
  });
});
