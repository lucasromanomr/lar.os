import { describe, expect, it } from "vitest";
import type { SshAccessDto } from "@/api/generated/SshAccessDto";
import { sshStateKey, tailnetHintKey, tailnetLocked } from "./ssh";

const on: SshAccessDto = {
  installed: true, enabled: true, running: true, enabledAtBoot: true, tailnetOnly: false, tailnetConnected: true,
};

describe("ssh", () => {
  it("names the server state", () => {
    expect(sshStateKey(on)).toBe("settings.advanced.ssh.on");
    expect(sshStateKey({ ...on, enabled: false })).toBe("settings.advanced.ssh.off");
    expect(sshStateKey({ ...on, installed: false })).toBe("settings.advanced.ssh.notInstalled");
  });

  it("locks the tailnet switch on only while off the tailnet", () => {
    expect(tailnetLocked(on)).toBe(false);
    const off = { ...on, tailnetConnected: false };
    expect(tailnetLocked(off)).toBe(true);
    expect(tailnetHintKey(off)).toBe("settings.advanced.ssh.tailnet.needsTailscale");
    expect(tailnetLocked({ ...off, tailnetOnly: true })).toBe(false);
    expect(tailnetLocked({ ...on, installed: false })).toBe(true);
  });
});
