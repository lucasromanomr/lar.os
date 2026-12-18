// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { SambaStatusDto } from "@/api/generated/SambaStatusDto";
import { SambaGroup } from "./SambaGroup";

const needs: SambaStatusDto = { installed: true, running: true, needsInclude: true, configPath: "/var/lib/lar/samba/lar.conf" };
const idle = { kind: "idle" } as const;

afterEach(cleanup);

describe("SambaGroup", () => {
  it("offers automatic setup without showing the manual line", () => {
    const onSetUp = vi.fn();
    render(<SambaGroup status={needs} trial={false} attempt={idle} onSetUp={onSetUp} />);
    fireEvent.click(screen.getByRole("button", { name: "Set up automatically" }));
    expect(onSetUp).toHaveBeenCalledOnce();
    expect(screen.queryByText(/include =/)).toBeNull();
  });

  it("after a failure shows why, a retry and the manual line as a last resort", () => {
    const onSetUp = vi.fn();
    render(<SambaGroup status={needs} trial={false} attempt={{ kind: "failed", reason: "noSmbConf" }} onSetUp={onSetUp} />);
    expect(screen.getByRole("alert").textContent).toContain("/etc/samba/smb.conf) wasn't found");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(onSetUp).toHaveBeenCalledOnce();
    expect(screen.getByText("Set it up by hand")).toBeTruthy();
    expect(screen.getByText("include = /var/lib/lar/samba/lar.conf")).toBeTruthy();
  });

  it("in trial mode explains that the existing installation serves the shares, with no button", () => {
    render(<SambaGroup status={needs} trial attempt={idle} onSetUp={vi.fn()} />);
    expect(screen.getByText("Managed outside LarOS")).toBeTruthy();
    expect(screen.getByText(/Finish the migration before changing file sharing/)).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.queryByText(/include =/)).toBeNull();
  });
});
