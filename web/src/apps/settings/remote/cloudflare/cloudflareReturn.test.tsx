// @vitest-environment happy-dom
import { StrictMode, useContext } from "react";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ApiError, api, notifyUnauthorized } from "@/api/client";
import type { AuthUser } from "@/api/contracts";
import type { ConnectTunnelDto } from "@/api/generated/ConnectTunnelDto";
import { cloudflareApi } from "@/api/remoteAccess";
import { App } from "@/App";
import { captureCloudflareReturn, markCloudflareSignIn } from "./captureCloudflareReturn";
import { CloudflareReturnContext } from "./connectionResult";
import { t } from "@/i18n";

const user: AuthUser = { username: "example", role: "admin" };
const choose: ConnectTunnelDto = { kind: "chooseAccount", accounts: [{ id: "example", name: "Example account" }] };

vi.mock("@/auth/AuthScreen", () => ({
  AuthScreen: ({ onDone }: { onDone: (value: AuthUser) => void }) => (
    <button onClick={() => onDone(user)}>LarOS sign-in</button>
  ),
}));

vi.mock("@/shell/Shell", () => ({
  Shell: () => {
    const { result } = useContext(CloudflareReturnContext);
    if (result && "text" in result) return <p>{result.text}</p>;
    return <p>{result?.kind ?? "desktop"}</p>;
  },
}));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  window.history.replaceState(null, "", "/");
});

function visit(response = "code=example-code&state=example-state") {
  window.history.pushState(null, "", `/connect/cloudflare#${response}`);
  const captured = captureCloudflareReturn(window);
  expect(window.location.hash).toBe("");
  expect(window.location.pathname).toBe("/");
  expect(window.history.state).toBeNull();
  return captured;
}

function signedIn() {
  return vi.spyOn(api, "authStatus").mockImplementation(async () => {
    expect(window.location.hash).toBe("");
    return { user, setupRequired: false };
  });
}

it("scrubs the fragment before the app starts and submits once across StrictMode, reload and Back", async () => {
  signedIn();
  const finish = vi.spyOn(cloudflareApi, "finishOAuth").mockImplementation(async () => {
    expect(window.location.hash).toBe("");
    expect(window.location.pathname).toBe("/");
    return choose;
  });
  const captured = visit();
  const app = render(<StrictMode><App cloudflareReturn={captured} /></StrictMode>);
  await screen.findByText("chooseAccount");
  expect(finish).toHaveBeenCalledExactlyOnceWith({ code: "example-code", state: "example-state" });
  app.unmount();

  // A reload on the replaced entry has no callback. Going back to it from another entry is the same.
  expect(captureCloudflareReturn(window)).toBeNull();
  window.history.pushState(null, "", "/?other=1");
  window.history.back();
  await waitFor(() => expect(window.location.search).toBe(""));
  expect(captureCloudflareReturn(window)).toBeNull();
  render(<App cloudflareReturn={captureCloudflareReturn(window)} />);
  await screen.findByText("desktop");
  expect(finish).toHaveBeenCalledOnce();
});

it("also scrubs and submits provider cancellation, including the issuer", async () => {
  signedIn();
  const finish = vi.spyOn(cloudflareApi, "finishOAuth").mockRejectedValue(new ApiError(400, "cloudflare_oauth_denied", "ignored"));
  render(<App cloudflareReturn={visit("error=access_denied&state=example-state&iss=https%3A%2F%2Fexample.com")} />);
  expect(await screen.findByText(t("cloudflareConnect.cancelled"))).toBeTruthy();
  expect(finish).toHaveBeenCalledExactlyOnceWith({ error: "access_denied", state: "example-state", iss: "https://example.com" });
});

it("rejects a malformed fragment without making a finish request", async () => {
  signedIn();
  const finish = vi.spyOn(cloudflareApi, "finishOAuth");
  render(<App cloudflareReturn={visit("state=example-state&code=one&code=two")} />);
  expect(await screen.findByText(t("cloudflareConnect.invalidResponse"))).toBeTruthy();
  expect(finish).not.toHaveBeenCalled();
});

it("opens LarOS sign-in for an expired session and discards the callback before sign-in", async () => {
  vi.spyOn(api, "authStatus").mockResolvedValue({ user: null, setupRequired: false });
  const finish = vi.spyOn(cloudflareApi, "finishOAuth");
  render(<StrictMode><App cloudflareReturn={visit()} /></StrictMode>);
  fireEvent.click(await screen.findByRole("button", { name: "LarOS sign-in" }));
  expect(await screen.findByText(t("cloudflareConnect.expiredSession"))).toBeTruthy();
  expect(finish).not.toHaveBeenCalled();
});

it("does not retry the code when the session expires during finish", async () => {
  signedIn();
  const finish = vi.spyOn(cloudflareApi, "finishOAuth").mockImplementation(async () => {
    notifyUnauthorized();
    throw new ApiError(401, "unauthorized", "ignored");
  });
  render(<StrictMode><App cloudflareReturn={visit()} /></StrictMode>);
  fireEvent.click(await screen.findByRole("button", { name: "LarOS sign-in" }));
  expect(await screen.findByText(t("cloudflareConnect.expiredSession"))).toBeTruthy();
  expect(finish).toHaveBeenCalledOnce();
});

it("resumes the paste step from a history entry that contains only a sign-in marker", async () => {
  signedIn();
  const finish = vi.spyOn(cloudflareApi, "finishOAuth");
  markCloudflareSignIn(true);
  expect(window.history.state).toEqual({ cloudflareSignIn: true });
  render(<App />);
  expect(await screen.findByText("paste")).toBeTruthy();
  expect(finish).not.toHaveBeenCalled();
});

it("asks for a new Cloudflare attempt when the session expired before returning to paste", async () => {
  vi.spyOn(api, "authStatus").mockResolvedValue({ user: null, setupRequired: false });
  const finish = vi.spyOn(cloudflareApi, "finishOAuth");
  markCloudflareSignIn(true);
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "LarOS sign-in" }));
  expect(await screen.findByText(t("cloudflareConnect.expiredSession"))).toBeTruthy();
  expect(window.history.state).toEqual({});
  expect(finish).not.toHaveBeenCalled();
});

it("the entry-point bootstrap scrubs the callback before exposing its one-use reader", async () => {
  window.history.pushState(null, "", "/connect/cloudflare?error=example#code=example-code&state=example-state");
  const { cloudflareReturn } = await import("./bootstrapCloudflareReturn");
  expect(window.location.pathname + window.location.search + window.location.hash).toBe("/");
  expect(cloudflareReturn?.take()).toEqual({ code: "example-code", state: "example-state" });
  expect(cloudflareReturn?.take()).toBeNull();
});
