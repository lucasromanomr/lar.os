// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { VmDto } from "@/api/generated/VmDto";
import { setTransport } from "@/api/client";
import { DeleteVmDialog } from "./DeleteVmDialog";
import type { VmsModel } from "./useVms";

const vm: VmDto = { name: "debian", uuid: "u", state: "shutOff", vcpus: 2, memoryMib: 2048, autostart: false };

describe("DeleteVmDialog", () => {
  it("can keep the disks", async () => {
    const urls: string[] = [];
    setTransport((url) => { urls.push(url); return Promise.resolve(new Response(null, { status: 204 })); });
    const model: VmsModel = { data: null, failed: false, busy: null, error: null, run: async (_k, work) => { await work(); return true; } };
    const onClose = vi.fn();
    render(<DeleteVmDialog vm={vm} model={model} onClose={onClose} />);
    fireEvent.click(screen.getByRole("switch", { name: "Keep the disk files" }));
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(urls).toEqual(["/api/v1/vms/debian?keepDisks=true"]);
  });
});
