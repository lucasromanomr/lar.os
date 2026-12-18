import { describe, expect, it } from "vitest";
import type { JournalEntryDto } from "@/api/journal";
import { journalFeed, journalLine } from "./journalFeed";

const entry: JournalEntryDto = {
  at: "2026-12-11T00:05:00Z", priority: "info", identifier: "lar", message: "listening",
  target: "lar::serve", fields: [{ key: "port", value: "3000" }],
};

describe("journalLine", () => {
  it("preserves the timestamp and metadata alongside the message", () => {
    expect(journalLine(entry)).toEqual({
      service: "lar", source: "stdout", origin: "app", text: "listening", level: "info",
      at: entry.at, target: entry.target, fields: entry.fields,
    });
  });

  it("uses the supplied priority and classifies systemd and the kernel", () => {
    expect(journalLine({ ...entry, priority: "error", identifier: "systemd" })).toMatchObject({ level: "error", source: "stderr", origin: "system" });
    expect(journalLine({ ...entry, priority: "warning", identifier: "kernel" })).toMatchObject({ level: "warn", source: "stderr", origin: "system" });
    expect(journalLine({ ...entry, priority: "notice", identifier: "smbd" })).toMatchObject({ level: "info", origin: "app" });
    expect(journalLine({ ...entry, priority: "debug" }).level).toBe("debug");
  });
});

it("formats journal days in the feed's requested language", () => {
  const day = new Intl.DateTimeFormat("pt-BR", { dateStyle: "long" }).format(new Date(entry.at));
  expect(journalFeed("lar", "pt-BR").dates?.day(entry.at)).toBe(day);
});
