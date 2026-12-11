// Pure rules of the New Machine form: defaults per source, choices that fit the host, the request.
import type { CreateVmDto } from "@/api/generated/CreateVmDto";
import type { VmNetworkDto } from "@/api/generated/VmNetworkDto";
import type { VmSupportDto } from "@/api/generated/VmSupportDto";

export type SourceKind = "homeAssistant" | "iso";

/** What the form holds; numbers stay text until sent, so typing is never fought. */
export type NewVmForm = {
  source: SourceKind;
  name: string;
  isoPath: string;
  vcpus: string;
  memoryMib: string;
  diskGib: string;
  network: VmNetworkDto;
};

/** Memory always left to the server, as the server's own rule (`HOST_RESERVE_MIB`). */
const RESERVE_MIB = 1024;
const MIN_MIB = 512;

/** Largest memory a machine may get on this host. */
export function maxMemoryMib(support: VmSupportDto): number {
  return Math.max(MIN_MIB, support.memoryMib - RESERVE_MIB);
}

/** Memory choices in MiB: 512 MiB, 1 GiB, then whole GiB up to what the host can spare. */
export function memoryChoices(support: VmSupportDto): number[] {
  const max = maxMemoryMib(support);
  const choices = [MIN_MIB];
  for (let gib = 1; gib * 1024 <= max; gib += gib < 4 ? 1 : 2) choices.push(gib * 1024);
  return choices;
}

/** Sensible starting values: Home Assistant gets 2 cores, 4 GiB when the host has room, 32 GiB. */
export function defaults(support: VmSupportDto, source: SourceKind): NewVmForm {
  const memory = Math.min(source === "homeAssistant" ? 4096 : 2048, maxMemoryMib(support));
  const fitting = memoryChoices(support).filter((m) => m <= memory).pop() ?? MIN_MIB;
  return {
    source,
    name: source === "homeAssistant" ? "home-assistant" : "",
    isoPath: "",
    vcpus: String(Math.min(2, support.cpus)),
    memoryMib: String(fitting),
    diskGib: source === "homeAssistant" ? "32" : "20",
    network: support.homeInterface ? "home" : "private",
  };
}

/** The request body. The server checks every rule again and words what is wrong. */
export function toRequest(form: NewVmForm): CreateVmDto {
  return {
    name: form.name.trim(),
    vcpus: Number(form.vcpus),
    memoryMib: Number(form.memoryMib),
    diskGib: Number(form.diskGib),
    source: form.source === "iso" ? { kind: "iso", path: form.isoPath.trim().replace(/^\/+/, "") } : { kind: "image", image: "homeAssistant" },
    network: form.network,
  };
}

/** Whether the form can be sent: a name, an ISO path when needed, and a whole disk size. */
export function canSend(form: NewVmForm): boolean {
  const disk = Number(form.diskGib);
  return form.name.trim() !== "" && Number.isInteger(disk) && disk > 0 && (form.source !== "iso" || form.isoPath.trim() !== "");
}
