import type { MountStateDto } from "@/api/generated/MountStateDto";
import type { RemoteMountDto } from "@/api/generated/RemoteMountDto";
import type { RemoteMountListDto } from "@/api/generated/RemoteMountListDto";
import type { BadgeTone } from "@/design";

/** Badge colour of a remote mount's state. */
export function mountStateTone(state: MountStateDto): BadgeTone {
  switch (state) {
    case "mounted": return "success";
    case "unmounted": return "neutral";
    case "error": return "danger";
    case "helperMissing": return "warning";
  }
}

/** Where the share lives, the way each protocol writes it: `//nas/Photos` or `nas:/srv/photos`. */
export function mountAddress(mount: Pick<RemoteMountDto, "kind" | "host" | "share">): string {
  return mount.kind === "smb" ? `//${mount.host}/${mount.share}` : `${mount.host}:${mount.share}`;
}

/** Packages to install on the server so both protocols can mount. */
export function missingHelpers(list: Pick<RemoteMountListDto, "smbAvailable" | "nfsAvailable">): string[] {
  return [list.smbAvailable ? null : "cifs-utils", list.nfsAvailable ? null : "nfs-common"].filter((p) => p !== null);
}
