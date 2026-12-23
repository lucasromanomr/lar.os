// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "@/api/client";
import { cloudflareApi, routesApi } from "@/api/remoteAccess";
import { appAddress, loadServerAddresses, resetServerAddresses, serverUrl, useServerAddresses } from "./serverAddresses";

const server = { hostname: "larpi", names: ["larpi", "larpi.local"], ips: ["192.168.8.181"] };

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  resetServerAddresses();
});

describe("server addresses store", () => {
  it("loads once and rewrites links to this server through the page's host", async () => {
    const addresses = vi.spyOn(api, "addresses").mockResolvedValue(server);
    const { result } = renderHook(() => useServerAddresses());
    await waitFor(() => expect(result.current.server).toEqual(server));
    await act(() => loadServerAddresses());
    expect(addresses).toHaveBeenCalledTimes(1);
    expect(serverUrl("http://192.168.8.181:8123/x")).toBe(`http://${location.hostname}:8123/x`);
    expect(serverUrl("http://192.168.8.1/")).toBe("http://192.168.8.1/");
  });

  it("retries after a failure", async () => {
    const addresses = vi.spyOn(api, "addresses").mockRejectedValueOnce(new Error("401")).mockResolvedValue(server);
    await loadServerAddresses();
    await loadServerAddresses();
    expect(addresses).toHaveBeenCalledTimes(2);
  });

  it("does not read the gateway when the page uses one of the server's own names", async () => {
    vi.spyOn(api, "addresses").mockResolvedValue({ ...server, names: [location.hostname] });
    const routes = vi.spyOn(routesApi, "list");
    await loadServerAddresses();
    expect(routes).not.toHaveBeenCalled();
    expect(appAddress({ webScheme: "http" as const, id: "a", webPort: 8080, webPath: "/" })).toBe(`http://${location.hostname}:8080/`);
  });

  it("uses publicHost without fetching routes or publications on a tunnel page", async () => {
    vi.stubGlobal("location", { protocol: "https:", hostname: "laros.example.com" });
    vi.spyOn(api, "addresses").mockResolvedValue(server);
    const routes = vi.spyOn(routesApi, "list");
    const publications = vi.spyOn(cloudflareApi, "publications");
    await loadServerAddresses();
    expect(routes).not.toHaveBeenCalled();
    expect(publications).not.toHaveBeenCalled();
    expect(appAddress({ webScheme: "http", id: "immich", webPort: 2283, webPath: "/", publicHost: "photos.example.com" }))
      .toBe("https://photos.example.com/");
  });
});
