// Mock of `/api/v1/vms`: a Raspberry Pi 5 running Home Assistant OS, with a stopped Debian.
// `sessionStorage["lar.mock.vms"] = "missing"` shows a Pi without the virtualization packages.
import type { VmDto } from "../generated/VmDto";
import type { VmsDto } from "../generated/VmsDto";
import { failure, json, type MockRoute, noContent } from "./respond";

let machines: VmDto[] = [
  { name: "home-assistant", uuid: "9b1f0c2e-1", state: "running", vcpus: 2, memoryMib: 4096, autostart: true },
  { name: "debian", uuid: "9b1f0c2e-2", state: "shutOff", vcpus: 2, memoryMib: 2048, autostart: false },
];

function snapshot(): VmsDto {
  const missing = globalThis.sessionStorage?.getItem("lar.mock.vms") === "missing";
  const problems = missing ? ["vms_libvirt_missing", "vms_qemu_missing", "vms_firmware_missing"] : [];
  return {
    support: { ready: !missing, arch: "aarch64", problems, cpus: 4, memoryMib: 8052 },
    machines: missing ? [] : machines,
  };
}

const AFTER: Record<string, VmDto["state"]> = { start: "running", shutdown: "shutOff", forceOff: "shutOff", restart: "running" };

/** Answers virtual machine requests. */
export const vmsMock: MockRoute = (method, url, body) => {
  if (url.pathname === "/api/v1/vms" && method === "GET") return json(200, snapshot());
  const match = /^\/api\/v1\/vms\/([^/]+)(\/power|\/autostart)?$/.exec(url.pathname);
  if (!match) return undefined;
  const name = decodeURIComponent(match[1] ?? "");
  const vm = machines.find((m) => m.name === name);
  if (!vm) return failure(404, "not_found", `machine ${name} not found`);
  if (match[2] === "/power" && method === "POST") {
    const action = (body as { action: string }).action;
    machines = machines.map((m) => (m === vm ? { ...m, state: AFTER[action] ?? m.state } : m));
    return noContent();
  }
  if (match[2] === "/autostart" && method === "PUT") {
    machines = machines.map((m) => (m === vm ? { ...m, autostart: (body as { on: boolean }).on } : m));
    return noContent();
  }
  if (!match[2] && method === "DELETE") {
    if (vm.state === "running") return failure(409, "vm_running", "shut it down first");
    machines = machines.filter((m) => m !== vm);
    return noContent();
  }
  return undefined;
};
