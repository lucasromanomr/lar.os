// Pure wording rules of the Virtual Machines app: states, actions and support problems.
import type { VmCreationDto } from "@/api/generated/VmCreationDto";
import type { VmPowerActionDto } from "@/api/generated/VmPowerActionDto";
import type { VmStateDto } from "@/api/generated/VmStateDto";
import type { BadgeTone } from "@/design";
import { isMessageKey, type MessageKey, t } from "@/i18n";

const STATE: Record<VmStateDto, { key: MessageKey; tone: BadgeTone }> = {
  running: { key: "vms.state.running", tone: "success" },
  paused: { key: "vms.state.paused", tone: "warning" },
  shutOff: { key: "vms.state.shutOff", tone: "neutral" },
  crashed: { key: "vms.state.crashed", tone: "danger" },
  busy: { key: "vms.state.busy", tone: "accent" },
};

/** The state's label and badge colour. */
export function stateLook(state: VmStateDto): { key: MessageKey; tone: BadgeTone } {
  return STATE[state];
}

/** The power actions that fit a state, the main one first. A busy machine can only be forced off. */
export function powerActions(state: VmStateDto): VmPowerActionDto[] {
  switch (state) {
    case "shutOff":
    case "crashed":
      return ["start"];
    case "paused":
      return ["start", "forceOff"];
    case "running":
      return ["shutdown", "restart", "forceOff"];
    case "busy":
      return ["forceOff"];
  }
}

/** Menu label of an action; a paused machine's start reads "Resume". */
export function actionKey(action: VmPowerActionDto, state: VmStateDto): MessageKey {
  if (action === "start" && state === "paused") return "vms.action.resume";
  return `vms.action.${action}` as const;
}

function camel(code: string): string {
  return code.replace(/_([a-z0-9])/g, (_, c: string) => c.toUpperCase());
}

/** Title and how-to-fix text of a support problem (`vms_libvirt_missing`). */
export function problemKeys(code: string): { title: MessageKey; fix: MessageKey } {
  const title = `vms.problem.${camel(code)}`;
  const fix = `${title}.fix`;
  if (isMessageKey(title) && isMessageKey(fix)) return { title, fix };
  return { title: "vms.problem.unknown", fix: "vms.problem.unknown.fix" };
}

const PACKAGES: Record<string, string> = {
  aarch64: "libvirt-daemon-system qemu-system-arm qemu-utils qemu-efi-aarch64",
  x86_64: "libvirt-daemon-system qemu-system-x86 qemu-utils ovmf",
};

const NEEDS_PACKAGES = new Set(["vms_libvirt_missing", "vms_qemu_missing", "vms_firmware_missing"]);

/** The Debian / Raspberry Pi OS command that installs what is missing, or `null` when packages would not help. */
export function installCommand(arch: string, problems: readonly string[]): string | null {
  const packages = PACKAGES[arch];
  if (!packages || !problems.some((p) => NEEDS_PACKAGES.has(p))) return null;
  return `sudo apt install --no-install-recommends ${packages}`;
}

/** What a creation is doing, in words ("Downloading 40%"). */
export function creationText(creation: VmCreationDto): string {
  if (creation.stage === "downloading" && creation.percent !== null) {
    return t("vms.create.downloadingPercent", { percent: creation.percent });
  }
  return t(`vms.create.${creation.stage}` as const);
}
