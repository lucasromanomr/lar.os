import { describe, expect, it } from "vitest";
import { describeChange } from "./describe";

const change = (method: string, path: string) => ({ id: 1, at: "", user: "lucas", method, path, status: 200, address: null });

describe("describeChange", () => {
  it("names known areas and reads the rest", () => {
    expect(describeChange(change("POST", "/api/v1/apps/immich/restart"))).toEqual({ area: "apps", raw: "apps", detail: "immich / restart", verb: "add" });
    expect(describeChange(change("DELETE", "/api/v1/files/Fotos%202024")).detail).toBe("Fotos 2024");
    expect(describeChange(change("PATCH", "/api/v1/settings")).verb).toBe("edit");
  });

  it("keeps unknown areas as they are", () => {
    expect(describeChange(change("PUT", "/api/v1/robots/1"))).toMatchObject({ area: null, raw: "robots" });
  });
});
