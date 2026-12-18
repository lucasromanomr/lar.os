import { describe, expect, it } from "vitest";
import type { PlannedEnvDto } from "@/api/appJobs";
import { changedEnv, initialEnv, isStillMissing, splitRows, suggestedEnv } from "./env";

const row = (name: string, value: string, need: PlannedEnvDto["need"], services = ["web"]): PlannedEnvDto => ({ services, name, value, need, description: null });
const rows = [row("TZ", "UTC", "set"), row("TOKEN", "", "missing", ["web", "worker"]), row("JWT_SECRET", "", "generated")];

describe("install variables", () => {
  it("starts from the catalog's values", () => {
    expect(initialEnv(rows)).toEqual({ "0": "UTC", "1": "", "2": "" });
  });

  it("puts the variables that need a look first", () => {
    expect(splitRows(rows)).toEqual({ needed: [1, 2], others: [0] });
  });

  it("tells when a missing variable is still empty", () => {
    expect(isStillMissing(rows[1]!, " ")).toBe(true);
    expect(isStillMissing(rows[1]!, "abc")).toBe(false);
    expect(isStillMissing(rows[2]!, "")).toBe(false);
  });

  it("sends only changed values, once per service", () => {
    expect(changedEnv(rows, initialEnv(rows))).toEqual([]);
    expect(changedEnv(rows, { "0": "UTC", "1": "abc", "2": "" })).toEqual([
      { service: "web", name: "TOKEN", value: "abc" },
      { service: "worker", name: "TOKEN", value: "abc" },
    ]);
    expect(changedEnv(rows, { "0": "Europe/Lisbon" })).toEqual([{ service: "web", name: "TZ", value: "Europe/Lisbon" }]);
  });
});

describe("direct installation addresses", () => {
  const urls = [row("APP_URL", "", "missing"), row("PASSWORD", "", "missing"), row("ROOT_URL", "", "missing")];
  const server = { hostname: "my-server.local", protocol: "http:" };

  it("uses the chosen port and leaves passwords and HTTPS-only endpoints alone", () => {
    const values = suggestedEnv(urls, "laros--docmost", 8081, server);
    expect(values).toEqual({ "0": "http://my-server.local:8081", "1": "", "2": "" });
    expect(suggestedEnv(urls, "laros--docmost", 8082, server)["0"]).toBe("http://my-server.local:8082");
    expect(changedEnv(urls, values)).toEqual([{ service: "web", name: "APP_URL", value: values["0"] }]);
  });

  it("preserves third-party defaults and never guesses an HTTPS proxy address", () => {
    expect(suggestedEnv(urls, "other", 8081, server)).toEqual(initialEnv(urls));
    expect(suggestedEnv(urls, "laros--docmost", 443, { ...server, protocol: "https:" })).toEqual(initialEnv(urls));
  });
});
