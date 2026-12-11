import { describe, expect, it } from "vitest";
import { journalLine } from "./journalFeed";

const time = new Intl.DateTimeFormat("en", { timeZone: "UTC", timeStyle: "short" });

describe("journalLine", () => {
  it("puts the local time before the message and keeps the program as the service", () => {
    const line = journalLine({ at: "2026-12-11T00:05:00Z", priority: "info", identifier: "lar", message: "listening" }, time);
    expect(line).toEqual({ service: "lar", source: "stdout", text: "12:05 AM listening", level: "info" });
  });

  it("colours by the journal's priority, not by guessing", () => {
    const at = "2026-12-11T00:00:00Z";
    expect(journalLine({ at, priority: "error", identifier: "", message: "info" }, time)).toMatchObject({ level: "error", source: "stderr" });
    expect(journalLine({ at, priority: "warning", identifier: "", message: "x" }, time)).toMatchObject({ level: "warn", source: "stderr" });
    expect(journalLine({ at, priority: "notice", identifier: "", message: "x" }, time).level).toBe("info");
    expect(journalLine({ at, priority: "debug", identifier: "", message: "x" }, time).level).toBe("debug");
  });
});
