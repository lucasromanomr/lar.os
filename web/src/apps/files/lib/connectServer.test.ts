import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/client";
import type { RemoteMountDto } from "@/api/generated/RemoteMountDto";
import { EMPTY_SERVER, defaultMountName, mountProblemKey, serverProblem, splitAddress, toMountRequest } from "./connectServer";

describe("connect to server", () => {
  it("names the mount after the share", () => {
    expect(defaultMountName("Photos")).toBe("Photos");
    expect(defaultMountName("/srv/photos/")).toBe("photos");
  });

  it("understands pasted smb:// and nfs:// addresses", () => {
    expect(splitAddress({ ...EMPTY_SERVER, host: "smb://nas.local/My%20Photos" })).toMatchObject({ kind: "smb", host: "nas.local", share: "My Photos" });
    expect(splitAddress({ ...EMPTY_SERVER, host: "nfs://10.0.0.2/srv/media" })).toMatchObject({ kind: "nfs", host: "10.0.0.2", share: "/srv/media" });
    expect(splitAddress({ ...EMPTY_SERVER, host: " nas " }).host).toBe("nas");
  });

  it("needs a host and a share, and sends a login only for SMB", () => {
    expect(serverProblem(EMPTY_SERVER)).toBe("host");
    expect(serverProblem({ ...EMPTY_SERVER, host: "nas" })).toBe("share");
    const smb = toMountRequest({ ...EMPTY_SERVER, host: "nas", share: "Photos", username: "ana", password: "x" });
    expect(smb).toMatchObject({ name: "Photos", username: "ana", password: "x" });
    const nfs = toMountRequest({ ...EMPTY_SERVER, kind: "nfs", host: "nas", share: "/srv/a", username: "ana" });
    expect(nfs.username).toBeUndefined();
  });

  it("explains mounts that did not work", () => {
    const mount = { state: "mounted" } as RemoteMountDto;
    expect(mountProblemKey(mount)).toBeNull();
    expect(mountProblemKey({ ...mount, state: "helperMissing" })).toBe("files.connect.error.helper");
    expect(mountProblemKey({ ...mount, state: "error" })).toBe("files.connect.error.mount");
    expect(mountProblemKey(new ApiError(409, "conflict", "x"))).toBe("files.connect.error.nameTaken");
  });
});
