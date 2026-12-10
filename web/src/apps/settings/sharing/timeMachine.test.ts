import { describe, expect, it } from "vitest";
import { parseQuota, timeMachineErrors, timeMachineForm, timeMachineRequest } from "./timeMachine";

const base = timeMachineForm({ enabled: true, name: "Time Machine", path: "TimeMachine", quotaGb: 500, users: ["lucas"] });

describe("time machine form", () => {
  it("round-trips the destination", () => {
    expect(base).toEqual({ enabled: true, name: "Time Machine", path: "TimeMachine", quota: "500", users: "lucas" });
    expect(timeMachineRequest(base)).toEqual({ enabled: true, name: "Time Machine", path: "TimeMachine", quotaGb: 500, users: ["lucas"] });
    expect(timeMachineRequest({ ...base, quota: "" }).quotaGb).toBeUndefined();
  });

  it("parses quotas", () => {
    expect(parseQuota("")).toBe(null);
    expect(parseQuota(" 2000 ")).toBe(2000);
    expect(parseQuota("0")).toBe("invalid");
    expect(parseQuota("1.5")).toBe("invalid");
    expect(parseQuota("1000001")).toBe("invalid");
  });

  it("needs users only when enabled and never the whole root", () => {
    expect(timeMachineErrors(base, [])).toEqual({});
    expect(timeMachineErrors({ ...base, users: "" }, [])).toEqual({ users: "settings.sharing.error.usersRequired" });
    expect(timeMachineErrors({ ...base, enabled: false, users: "" }, [])).toEqual({});
    expect(timeMachineErrors({ ...base, path: "/" }, ["time machine"])).toEqual({
      name: "settings.sharing.error.nameTaken",
      path: "settings.sharing.error.pathRoot",
    });
  });
});
