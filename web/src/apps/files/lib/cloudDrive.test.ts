import { describe, expect, it } from "vitest";
import { accessRevoked, DEFAULT_DRIVE_FORM, driveFolder, driveFormProblem, driveNameOk, looksLikeReturnAddress, stateTone } from "./cloudDrive";

const form = { ...DEFAULT_DRIVE_FORM, clientId: "1234-abc.apps.googleusercontent.com", clientSecret: "GOCSPX-abc_123" };

describe("driveFormProblem", () => {
  it("accepts a complete form", () => {
    expect(driveFormProblem(form)).toBeNull();
  });

  it("points at the first bad field", () => {
    expect(driveFormProblem({ ...form, name: "a/b" })).toBe("name");
    expect(driveFormProblem({ ...form, clientId: "" })).toBe("clientId");
    expect(driveFormProblem({ ...form, clientId: "-x" })).toBe("clientId");
    expect(driveFormProblem({ ...form, clientSecret: "has space" })).toBe("clientSecret");
  });

  it("checks folder names like the server", () => {
    expect(driveNameOk("Google Drive")).toBe(true);
    expect(driveNameOk(".hidden")).toBe(false);
    expect(driveNameOk("x".repeat(65))).toBe(false);
    expect(driveNameOk("tab\there")).toBe(false);
    expect(driveNameOk("  ")).toBe(false);
  });
});

describe("looksLikeReturnAddress", () => {
  it("accepts the loopback address Google sends the browser to", () => {
    expect(looksLikeReturnAddress("http://127.0.0.1:53682/?state=abc&code=4/0Ab")).toBe(true);
    expect(looksLikeReturnAddress(" http://localhost:53682/?state=abc&error=access_denied ")).toBe(true);
  });

  it("rejects other text", () => {
    expect(looksLikeReturnAddress("4/0Ab")).toBe(false);
    expect(looksLikeReturnAddress("https://accounts.google.com/?code=1")).toBe(false);
    expect(looksLikeReturnAddress("http://127.0.0.1:53682/")).toBe(false);
  });
});

describe("drive state", () => {
  it("colours states", () => {
    expect(stateTone("mounted")).toBe("success");
    expect(stateTone("error")).toBe("danger");
    expect(stateTone("mounting")).toBe("accent");
    expect(stateTone("notConnected")).toBe("neutral");
  });

  it("recognises revoked access", () => {
    expect(accessRevoked({ error: "couldn't fetch token: invalid_grant" })).toBe(true);
    expect(accessRevoked({ error: null })).toBe(false);
  });

  it("finds the folder of a mounted drive", () => {
    expect(driveFolder({ state: "mounted", mountPoint: "/DATA/Volumes/Google Drive" })).toBe("Volumes/Google Drive");
    expect(driveFolder({ state: "connected", mountPoint: "/DATA/Volumes/Google Drive" })).toBeNull();
    expect(driveFolder({ state: "mounted", mountPoint: null })).toBeNull();
  });
});
