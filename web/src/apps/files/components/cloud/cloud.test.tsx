import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import type { CloudDrive } from "@/api/cloudDrives";
import type { ConnectDrive } from "../../hooks/useConnectDrive";
import type { DriveActions } from "../../hooks/useDriveActions";
import { DEFAULT_DRIVE_FORM } from "../../lib/cloudDrive";
import { ClientStep } from "./ClientStep";
import { DriveRow, driveSubtitle } from "./DriveRow";
import { SignInStep } from "./SignInStep";

const drive = (patch: Partial<CloudDrive> = {}): CloudDrive => ({
  id: 1, name: "Google Drive", provider: "googleDrive", clientId: "id", readOnly: false, autoMount: true,
  state: "mounted", mountPoint: "/DATA/Volumes/Google Drive", error: null, missingPackages: [], ...patch,
});
const actions = { dialog: null, setDialog: vi.fn(), mount: vi.fn(), unmount: vi.fn(), remove: vi.fn(), reconnect: vi.fn() } as unknown as DriveActions;
const flow = (patch: Partial<ConnectDrive> = {}): ConnectDrive => ({
  step: "signin", form: DEFAULT_DRIVE_FORM, setForm: vi.fn(), signIn: { authUrl: "https://accounts.google.com/o/oauth2/auth?x=1", expiresInSeconds: 600 },
  mode: "address", setMode: vi.fn(), pasted: "", setPasted: vi.fn(), result: null, error: null, busy: false,
  create: vi.fn(), restart: vi.fn(), finish: vi.fn(), ...patch,
});

describe("DriveRow", () => {
  it("shows a mounted drive as openable with its badge", () => {
    const html = renderToStaticMarkup(<DriveRow drive={drive()} actions={actions} onOpen={vi.fn()} />);
    expect(html).toContain("Mounted");
    expect(html).toContain('aria-label="Actions for “Google Drive”"');
    expect(html).toContain("<button");
  });

  it("says what to do when something is wrong", () => {
    expect(driveSubtitle(drive({ state: "error", error: "couldn't fetch token: invalid_grant" }))).toContain("Sign In Again");
    expect(driveSubtitle(drive({ state: "helperMissing", missingPackages: ["rclone", "fuse3"] }))).toBe("Missing on the server: rclone, fuse3");
    expect(driveSubtitle(drive({ readOnly: true }))).toBe("Volumes/Google Drive · read only");
    expect(driveSubtitle(drive({ state: "connected" }))).toBe("Not mounted");
    expect(driveSubtitle(drive({ state: "notConnected" }))).toContain("Sign In Again");
  });
});

describe("ClientStep", () => {
  it("asks for the name, client id and secret, with the setup steps", () => {
    const html = renderToStaticMarkup(<ClientStep form={DEFAULT_DRIVE_FORM} onChange={vi.fn()} />);
    expect(html).toContain('value="Google Drive"');
    expect(html).toContain("Client ID");
    expect(html).toContain('type="password"');
    expect(html).toContain("How to create the client");
    expect(html).not.toContain("Only letters");
  });

  it("flags a client id the server would refuse", () => {
    const html = renderToStaticMarkup(<ClientStep form={{ ...DEFAULT_DRIVE_FORM, clientId: "bad id" }} onChange={vi.fn()} />);
    expect(html).toContain("Only letters");
  });
});

describe("SignInStep", () => {
  it("links to Google in a new tab and hints at a wrong-looking address", () => {
    const html = renderToStaticMarkup(<SignInStep flow={flow({ pasted: "hello" })} />);
    expect(html).toContain('href="https://accounts.google.com/o/oauth2/auth?x=1"');
    expect(html).toContain('target="_blank"');
    expect(html).toContain("http://127.0.0.1:53682/");
  });

  it("offers the rclone command for the token path", () => {
    const html = renderToStaticMarkup(<SignInStep flow={flow({ mode: "token" })} />);
    expect(html).toContain("rclone authorize");
    expect(html).toContain("<textarea");
  });
});
