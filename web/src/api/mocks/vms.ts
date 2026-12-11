// Mock of `/api/v1/vms`: a Raspberry Pi 5 running Home Assistant OS, with a stopped Debian.
// `sessionStorage["lar.mock.vms"] = "missing"` shows a Pi without the virtualization packages.
import type { CreateVmDto } from "../generated/CreateVmDto";
import type { VmCreationDto } from "../generated/VmCreationDto";
import type { VmDto } from "../generated/VmDto";
import type { VmsDto } from "../generated/VmsDto";
import { failure, json, type MockRoute, noContent } from "./respond";

let machines: VmDto[] = [
  { name: "home-assistant", uuid: "9b1f0c2e-1", state: "running", vcpus: 2, memoryMib: 4096, autostart: true },
  { name: "debian", uuid: "9b1f0c2e-2", state: "shutOff", vcpus: 2, memoryMib: 2048, autostart: false },
];

let creating: VmCreationDto[] = [];

/** Each read moves downloads on by a third; a finished one becomes a running machine. */
function advance(): void {
  const done = creating.filter((c) => c.stage === "downloading" && (c.percent ?? 0) >= 90);
  machines = [...machines, ...done.map((c) => ({ name: c.name, uuid: `mock-${c.name}`, state: "running" as const, vcpus: 2, memoryMib: 4096, autostart: false }))];
  creating = creating.filter((c) => !done.includes(c)).map((c) => (c.stage === "downloading" ? { ...c, percent: Math.min(90, (c.percent ?? 0) + 30) } : c));
}

/** A new machine; one called "fail" shows the failure row. */
function create(dto: CreateVmDto): Response {
  if ([...machines, ...creating].some((m) => m.name === dto.name)) {
    return json(409, { error: "taken", code: "vm_name_taken", params: { name: dto.name } });
  }
  const failed = dto.name === "fail";
  creating = [...creating, { name: dto.name, stage: failed ? "failed" : "downloading", percent: failed ? null : 10, errorCode: failed ? "vm_image_download_failed" : null }];
  return new Response(null, { status: 202 });
}

function snapshot(): VmsDto {
  advance();
  const missing = globalThis.sessionStorage?.getItem("lar.mock.vms") === "missing";
  const problems = missing ? ["vms_libvirt_missing", "vms_qemu_missing", "vms_firmware_missing"] : [];
  return {
    support: { ready: !missing, arch: "aarch64", problems, cpus: 4, memoryMib: 8052, homeInterface: "eth0" },
    machines: missing ? [] : machines,
    creating: missing ? [] : creating,
  };
}

const AFTER: Record<string, VmDto["state"]> = { start: "running", shutdown: "shutOff", forceOff: "shutOff", restart: "running" };

/** Answers virtual machine requests. */
export const vmsMock: MockRoute = (method, url, body) => {
  if (url.pathname === "/api/v1/vms" && method === "GET") return json(200, snapshot());
  if (url.pathname === "/api/v1/vms" && method === "POST") return create(body as CreateVmDto);
  const dismissed = /^\/api\/v1\/vms\/creations\/([^/]+)$/.exec(url.pathname);
  if (dismissed && method === "DELETE") {
    creating = creating.filter((c) => !(c.name === decodeURIComponent(dismissed[1] ?? "") && c.stage === "failed"));
    return noContent();
  }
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
