// An app's settings as the form holds them, and the smallest PATCH that saves the changes.
import type { AppNetworkDto, AppSettingsDto, AppSettingsPatch, GpuDto, GpuModeDto, ImagePolicyDto, RestartPolicyDto } from "@/api/appJobs";

/** Mirrors the server: below this most apps do not start. */
export const MIN_MEMORY_MIB = 32;

export type SettingsDraft = {
  autoUpdate: boolean;
  /** Open the app's page in a LarOS window instead of a browser tab. */
  openInWindow: boolean;
  restart: RestartPolicyDto;
  /** Empty for the app's own limit. */
  memoryMib: string;
  readOnly: string[];
  network: AppNetworkDto;
  gpu: GpuModeDto;
  imagePolicy: ImagePolicyDto;
};

/** The form's starting values. */
export function draftOf(s: AppSettingsDto): SettingsDraft {
  return { autoUpdate: s.autoUpdate, openInWindow: s.openInWindow, restart: s.restart, memoryMib: s.memoryMib === null ? "" : String(s.memoryMib), readOnly: s.readOnly, network: s.network, gpu: s.gpu, imagePolicy: s.imagePolicy };
}

/** The memory field as a number (0 = no limit), or `null` when it is not a valid limit. */
export function parseMemory(text: string): number | null {
  const trimmed = text.trim();
  if (trimmed === "") return 0;
  if (!/^\d{1,7}$/.test(trimmed)) return null;
  const mib = Number(trimmed);
  return mib >= MIN_MEMORY_MIB && mib <= 1024 * 1024 ? mib : null;
}

const sameSet = (a: readonly string[], b: readonly string[]) => a.length === b.length && a.every((x) => b.includes(x));

/** Only the changed fields; `"memory"` when the memory field is invalid. */
export function patchOf(saved: AppSettingsDto, draft: SettingsDraft): AppSettingsPatch | "memory" {
  const memory = parseMemory(draft.memoryMib);
  if (memory === null) return "memory";
  const patch: AppSettingsPatch = {};
  if (draft.autoUpdate !== saved.autoUpdate) patch.autoUpdate = draft.autoUpdate;
  if (draft.openInWindow !== saved.openInWindow) patch.openInWindow = draft.openInWindow;
  if (draft.restart !== saved.restart) patch.restart = draft.restart;
  if (memory !== (saved.memoryMib ?? 0)) patch.memoryMib = memory;
  if (!sameSet(draft.readOnly, saved.readOnly)) patch.readOnly = draft.readOnly;
  if (draft.network !== saved.network) patch.network = draft.network;
  if (draft.gpu !== saved.gpu) patch.gpu = draft.gpu;
  if (draft.imagePolicy !== saved.imagePolicy) patch.imagePolicy = draft.imagePolicy;
  return patch;
}

const NO_RESTART: ReadonlySet<string> = new Set(["autoUpdate", "openInWindow"]);

/** Whether saving `patch` restarts the app (anything beyond the auto-update and window switches). */
export function restartsApp(patch: AppSettingsPatch): boolean {
  return Object.keys(patch).some((key) => !NO_RESTART.has(key));
}

/** The hardware an app would get, in short: `renderD128, video19, media0` or `NVIDIA`. */
export function gpuSummary(gpu: GpuDto): string {
  const nodes = [...gpu.renderNodes, ...gpu.videoDevices].map((p) => p.slice(p.lastIndexOf("/") + 1));
  return [...(gpu.nvidia ? ["NVIDIA"] : []), ...nodes].join(", ");
}

/** `readOnly` with `path` added or removed. */
export function toggleReadOnly(readOnly: readonly string[], path: string, on: boolean): string[] {
  const rest = readOnly.filter((p) => p !== path);
  return on ? [...rest, path] : rest;
}
