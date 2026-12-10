import { describe, expect, it } from "vitest";
import type { RemoteMountDto } from "@/api/generated/RemoteMountDto";
import { EMPTY_FORM, checkForm, formFromMount, suggestName, toCreateRequest, toUpdateRequest } from "./mountForm";

const SAVED: RemoteMountDto = {
  id: 1, name: "NAS", kind: "smb", host: "nas.local", share: "Photos", username: "lucas", hasPassword: true, version: null,
  readOnly: false, autoMount: true, state: "mounted", mountPoint: "/DATA/Volumes/NAS", error: null, missingPackage: null,
};

describe("checkForm", () => {
  it("accepts a filled SMB form and a guest one", () => {
    expect(checkForm({ ...EMPTY_FORM, host: "nas.local", share: "Photos" }, false)).toEqual({});
  });

  it("flags a bad host, a missing share, a relative NFS export and a password without user", () => {
    expect(checkForm({ ...EMPTY_FORM, host: "-bad host" }, false)).toMatchObject({ host: "settings.storage.form.error.host", share: "settings.storage.form.error.share" });
    expect(checkForm({ ...EMPTY_FORM, kind: "nfs", host: "srv", share: "srv/x" }, false).share).toBe("settings.storage.form.error.nfsPath");
    expect(checkForm({ ...EMPTY_FORM, host: "nas", share: "a", password: "x" }, false).username).toBe("settings.storage.form.error.passwordWithoutUser");
  });
});

describe("toCreateRequest", () => {
  it("suggests the name from the share and leaves guest credentials out", () => {
    expect(toCreateRequest({ ...EMPTY_FORM, host: " nas ", share: "/srv/photos/", kind: "nfs", username: "x", password: "y" })).toEqual({
      name: "photos", kind: "nfs", host: "nas", share: "/srv/photos/", readOnly: false, autoMount: true,
    });
  });

  it("sends the SMB login", () => {
    expect(toCreateRequest({ ...EMPTY_FORM, name: "Mine", host: "nas", share: "A", username: "u", password: "p" })).toMatchObject({ username: "u", password: "p" });
  });
});

describe("toUpdateRequest", () => {
  it("sends only what changed and keeps the stored password when empty", () => {
    expect(toUpdateRequest({ ...formFromMount(SAVED), readOnly: true }, SAVED)).toEqual({ readOnly: true });
  });

  it("switches to guest with an empty username", () => {
    expect(toUpdateRequest({ ...formFromMount(SAVED), username: "" }, SAVED)).toEqual({ username: "" });
  });

  it("sends a new password", () => {
    expect(toUpdateRequest({ ...formFromMount(SAVED), password: "new" }, SAVED)).toEqual({ password: "new" });
  });
});

describe("suggestName", () => {
  it("uses the last share segment, or the host", () => {
    expect(suggestName({ ...EMPTY_FORM, share: "Photos\\2024" })).toBe("2024");
    expect(suggestName({ ...EMPTY_FORM, host: "nas" })).toBe("nas");
  });
});
