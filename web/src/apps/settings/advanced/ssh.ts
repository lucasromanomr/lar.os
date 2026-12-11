import type { SshAccessDto } from "@/api/generated/SshAccessDto";
import type { MessageKey } from "@/i18n";

/** The line under the SSH switch: on, off or not installed. */
export function sshStateKey(ssh: SshAccessDto): MessageKey {
  if (!ssh.installed) return "settings.advanced.ssh.notInstalled";
  return ssh.enabled ? "settings.advanced.ssh.on" : "settings.advanced.ssh.off";
}

/**
 * The tailnet switch can only be turned on while this server is on a tailnet: otherwise nobody
 * could sign in at all. Turning it off always works.
 */
export function tailnetLocked(ssh: SshAccessDto): boolean {
  return !ssh.installed || (!ssh.tailnetOnly && !ssh.tailnetConnected);
}

/** The line under the tailnet switch: what it does, or why it cannot be turned on now. */
export function tailnetHintKey(ssh: SshAccessDto): MessageKey {
  return tailnetLocked(ssh) && ssh.installed ? "settings.advanced.ssh.tailnet.needsTailscale" : "settings.advanced.ssh.tailnet.hint";
}
