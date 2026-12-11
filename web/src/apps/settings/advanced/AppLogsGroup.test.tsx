// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import { appsMockRoute } from "@/api/mockApps";
import { AppLogsGroup } from "./AppLogsGroup";

const opened = vi.hoisted(() => vi.fn());
vi.mock("@/apps/installed/openAppSettings", () => ({ openAppSettings: opened }));

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("AppLogsGroup", () => {
  it("lists the installed apps and opens the logs of the one picked", async () => {
    setTransport((url) => Promise.resolve(Response.json(appsMockRoute("GET", new URL(url, "http://lar.test")))));
    render(<AppLogsGroup />);
    fireEvent.click(await screen.findByRole("button", { name: "DNS Shield" }));
    expect(opened).toHaveBeenCalledWith("dns-shield", "logs");
  });

  it("says so when the apps cannot be read", async () => {
    setTransport(() => Promise.reject(new Error("offline")));
    render(<AppLogsGroup />);
    expect(await screen.findByText("Could not read the installed apps.")).toBeTruthy();
  });
});
