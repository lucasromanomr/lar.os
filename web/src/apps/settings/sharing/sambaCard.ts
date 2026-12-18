// Which state the Samba card on the Sharing page shows, from the server's status, trial mode and
// the last "Set up automatically" attempt. Pure, so every state is tested without rendering.
import { ApiError } from "@/api/client";
import type { SambaSetupDto } from "@/api/generated/SambaSetupDto";
import type { SambaStatusDto } from "@/api/generated/SambaStatusDto";

/** Why a setup attempt failed, each with its own message. */
export type SetupFailure = "noSmbConf" | "rejected" | "toolsMissing" | "changed" | "reloadFailed" | "generic";

/** The last "Set up automatically" attempt on this page. */
export type SetupAttempt = { kind: "idle" } | { kind: "running" } | { kind: "failed"; reason: SetupFailure };

/** What the card shows. `manual` is the last-resort line to type by hand, under the error. */
export type SambaCardState =
  | { kind: "missing" }
  | { kind: "trial" }
  /** `ready` is false until trial mode is known, so the button cannot be pressed in trial mode. */
  | { kind: "needsSetup"; ready: boolean }
  | { kind: "settingUp" }
  | { kind: "failed"; reason: SetupFailure; manual: string }
  | { kind: "stopped" }
  | { kind: "running" };

/** The command that starts Samba, for the manual fallback after a failed reload. */
export const RESTART_COMMAND = "sudo systemctl restart smbd";

/**
 * Decides the card's state. Trial mode wins over any setup state: the existing installation still serves the shares
 * from the same smb.conf, so LarOS offers no button and no manual line there. `trial` is `null`
 * while the server summary is still loading.
 */
export function sambaCardState(status: SambaStatusDto, trial: boolean | null, attempt: SetupAttempt): SambaCardState {
  if (!status.installed) return { kind: "missing" };
  if (trial) return status.needsInclude ? { kind: "trial" } : status.running ? { kind: "running" } : { kind: "stopped" };
  if (attempt.kind === "running") return { kind: "settingUp" };
  if (attempt.kind === "failed") {
    const manual = attempt.reason === "reloadFailed" ? RESTART_COMMAND : `include = ${status.configPath}`;
    return { kind: "failed", reason: attempt.reason, manual };
  }
  if (status.needsInclude) return { kind: "needsSetup", ready: trial !== null };
  return status.running ? { kind: "running" } : { kind: "stopped" };
}

/** The outcome of `POST /api/v1/shares/setup`: `null` when Samba now serves the shares. */
export function setupOutcome(result: SambaSetupDto): SetupFailure | null {
  return result.reloaded ? null : "reloadFailed";
}

/** Why the setup call failed, from the server's stable error `code`. */
export function setupFailure(error: unknown): SetupFailure {
  if (!(error instanceof ApiError)) return "generic";
  switch (error.code) {
    case "not_found":
      return "noSmbConf";
    case "invalid":
      return "rejected";
    case "unavailable":
      return "toolsMissing";
    case "conflict":
      return "changed";
    default:
      return "generic";
  }
}
