// Turns the powers an app asks for into a short list the install dialog can show.
import type { PermissionsDto } from "@/api/appJobs";

/**
 * One line of the list: a translation key, whether it reaches the whole server (the same powers
 * as the server's `Permissions::is_elevated`), and an optional detail.
 */
export type PermissionLine = { key: PermissionKey; elevated: boolean; detail?: string };

export type PermissionKey =
  | "apps.store.perm.privileged"
  | "apps.store.perm.dockerSocket"
  | "apps.store.perm.hostNetwork"
  | "apps.store.perm.hostProcesses"
  | "apps.store.perm.systemPaths"
  | "apps.store.perm.devices"
  | "apps.store.perm.capabilities"
  | "apps.store.perm.securityOptions"
  | "apps.store.perm.sharedFolders"
  | "apps.store.perm.isolated";

/** The lines, most powerful first; one "isolated" line when the app asks for nothing. */
export function permissionLines(p: PermissionsDto): PermissionLine[] {
  const lines: PermissionLine[] = [];
  const add = (on: boolean, key: PermissionKey, elevated: boolean, detail?: readonly string[]) => {
    if (on) lines.push(detail && detail.length > 0 ? { key, elevated, detail: detail.join(", ") } : { key, elevated });
  };
  add(p.privileged, "apps.store.perm.privileged", true);
  add(p.dockerSocket, "apps.store.perm.dockerSocket", true);
  add(p.hostNetwork, "apps.store.perm.hostNetwork", true);
  add(p.hostProcesses, "apps.store.perm.hostProcesses", true);
  add(p.systemPaths.length > 0, "apps.store.perm.systemPaths", true, p.systemPaths);
  add(p.devices.length > 0, "apps.store.perm.devices", true, p.devices);
  add(p.capabilities.length > 0, "apps.store.perm.capabilities", true, p.capabilities);
  add(p.securityOptions.length > 0, "apps.store.perm.securityOptions", true, p.securityOptions);
  add(p.sharedFolders.length > 0, "apps.store.perm.sharedFolders", false, p.sharedFolders);
  return lines.length > 0 ? lines : [{ key: "apps.store.perm.isolated", elevated: false }];
}
