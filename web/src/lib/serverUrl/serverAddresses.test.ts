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

  it("reads the gateway when the page uses a published name and opens the app's own name", async () => {
    vi.stubGlobal("location", { protocol: "https:", hostname: "laros.example.com" });
    vi.spyOn(api, "addresses").mockResolvedValue(server);
    vi.spyOn(routesApi, "list").mockResolvedValue([{ id: 1, hostname: "photos.lan", target: "http://127.0.0.1:2283", gate: true, appId: "immich", enabled: true }]);
    vi.spyOn(cloudflareApi, "publications").mockResolvedValue([
      { id: 1, hostname: "laros.example.com", url: "https://laros.example.com", routeId: null, createdRoute: false, createdDnsRecord: true },
      { id: 2, hostname: "photos.example.com", url: "https://photos.example.com", routeId: 1, createdRoute: true, createdDnsRecord: true },
    ]);
    await loadServerAddresses();
    expect(appAddress({ webScheme: "http" as const, id: "immich", webPort: 2283, webPath: "/" })).toBe("https://photos.example.com/");
  });

  it("survives a gateway that cannot be read", async () => {
    vi.stubGlobal("location", { protocol: "https:", hostname: "laros.example.com" });
    vi.spyOn(api, "addresses").mockResolvedValue(server);
    const routes = vi.spyOn(routesApi, "list").mockRejectedValue(new Error("down"));
    vi.spyOn(cloudflareApi, "publications").mockResolvedValue([]);
    await loadServerAddresses();
    expect(routes).toHaveBeenCalledTimes(1);
    expect(appAddress({ webScheme: "http" as const, id: "a", webPort: 8080, webPath: "/" })).toBe("http://laros.example.com:8080/");
  });
});
