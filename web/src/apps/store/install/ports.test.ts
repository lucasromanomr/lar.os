import { describe, expect, it } from "vitest";
import type { PlannedPortDto } from "@/api/appJobs";
import { changedChoices, choicesProblem, initialChoices, parsePort } from "./ports";

const port = (p: number, inUse = false, suggestion: number | null = null): PlannedPortDto => ({
  service: "web",
  port: p,
  target: p,
  protocol: "tcp",
  hostPort: p,
  inUse,
  suggestion,
});

describe("install ports", () => {
  it("pre-fills clashing ports with the suggestion", () => {
    expect(initialChoices([port(8080, true, 8081), port(9000)])).toEqual({ "8080": 8081 });
  });

  it("parses only valid port numbers", () => {
    expect(parsePort("8080")).toBe(8080);
    for (const bad of ["", "0", "65536", "80a", "-1", "1.5"]) expect(parsePort(bad)).toBeNull();
  });

  it("flags ports still in use and duplicates", () => {
    expect(choicesProblem([port(8080, true)], {})).toBe("apps.store.ports.stillInUse");
    expect(choicesProblem([port(8080), port(9000)], { "8080": 9000 })).toBe("apps.store.ports.duplicate");
    expect(choicesProblem([port(8080, true, 8081)], { "8080": 8081 })).toBeNull();
  });

  it("sends only ports that move", () => {
    expect(changedChoices([port(8080), port(9000)], { "8080": 8080, "9000": 9100 })).toEqual({ "9000": 9100 });
  });
});
