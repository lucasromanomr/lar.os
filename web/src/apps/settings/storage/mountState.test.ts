import { describe, expect, it } from "vitest";
import { missingHelpers, mountAddress, mountStateTone } from "./mountState";

describe("mountState", () => {
  it("colours states", () => {
    expect(mountStateTone("mounted")).toBe("success");
    expect(mountStateTone("helperMissing")).toBe("warning");
    expect(mountStateTone("error")).toBe("danger");
  });

  it("writes addresses per protocol", () => {
    expect(mountAddress({ kind: "smb", host: "nas", share: "Photos" })).toBe("//nas/Photos");
    expect(mountAddress({ kind: "nfs", host: "nas", share: "/srv/x" })).toBe("nas:/srv/x");
  });

  it("lists the packages to install", () => {
    expect(missingHelpers({ smbAvailable: true, nfsAvailable: false })).toEqual(["nfs-common"]);
    expect(missingHelpers({ smbAvailable: false, nfsAvailable: false })).toEqual(["cifs-utils", "nfs-common"]);
    expect(missingHelpers({ smbAvailable: true, nfsAvailable: true })).toEqual([]);
  });
});
