// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setTransport } from "@/api/client";
import { activityMock } from "@/api/mocks/activity";
import { ActivityPage } from "./ActivityPage";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("ActivityPage", () => {
  it("lists changes in words with who made them", async () => {
    setTransport((url, init) => Promise.resolve(activityMock(init?.method ?? "GET", new URL(url, "http://lar.test"), undefined) ?? Response.error()));
    render(<ActivityPage />);
    expect(await screen.findByText("Action · Apps")).toBeTruthy();
    expect(screen.getByText("immich / restart")).toBeTruthy();
    expect(screen.getByText("Fotos 2023 / rascunho.jpg")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Show Older" })).toBeNull();
  });
});
