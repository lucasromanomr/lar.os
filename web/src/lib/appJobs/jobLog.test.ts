import { describe, expect, it } from "vitest";
import type { JobLogLineDto } from "@/api/appJobs";
import { JOB_LOG_KEEP, logText, mergeLines } from "./jobLog";

const line = (seq: number, level: JobLogLineDto["level"] = "info"): JobLogLineDto => ({ seq, at: "2026-12-10T10:00:00Z", level, text: `line ${seq}` });

describe("mergeLines", () => {
  it("adds only lines it has not seen, in order", () => {
    const merged = mergeLines([line(1), line(2)], [line(2), line(4), line(3)]);
    expect(merged.map((l) => l.seq)).toEqual([1, 2, 3, 4]);
  });

  it("keeps the same array when nothing is new, and bounds the length", () => {
    const current = [line(1)];
    expect(mergeLines(current, [line(1)])).toBe(current);
    const many = Array.from({ length: JOB_LOG_KEEP + 10 }, (_, i) => line(i + 1));
    const merged = mergeLines([], many);
    expect(merged).toHaveLength(JOB_LOG_KEEP);
    expect(merged[0]?.seq).toBe(11);
  });
});

describe("logText", () => {
  it("writes one plain line per entry", () => {
    expect(logText([line(1), line(2, "error")])).toBe("2026-12-10T10:00:00Z INFO  line 1\n2026-12-10T10:00:00Z ERROR line 2");
  });
});
