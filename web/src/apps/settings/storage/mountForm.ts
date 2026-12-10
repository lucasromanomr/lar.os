// The add / edit form of a network location, as pure functions: what the fields hold, what is
// wrong with them, and the request body they become. The server validates everything again.

import type { CreateRemoteMountRequest } from "@/api/generated/CreateRemoteMountRequest";
import type { RemoteMountDto } from "@/api/generated/RemoteMountDto";
import type { ShareKindDto } from "@/api/generated/ShareKindDto";
import type { UpdateRemoteMountRequest } from "@/api/generated/UpdateRemoteMountRequest";
import type { MessageKey } from "@/i18n";

export type MountForm = {
  name: string;
  kind: ShareKindDto;
  host: string;
  share: string;
  /** SMB only; empty means guest. */
  username: string;
  /** Empty when editing keeps the stored password. */
  password: string;
  readOnly: boolean;
  autoMount: boolean;
};

export type FormErrors = Partial<Record<keyof MountForm, MessageKey>>;

export const EMPTY_FORM: MountForm = { name: "", kind: "smb", host: "", share: "", username: "", password: "", readOnly: false, autoMount: true };

/** The form filled with a saved mount; the password is never sent back by the server. */
export function formFromMount(mount: RemoteMountDto): MountForm {
  const { name, kind, host, share, readOnly, autoMount } = mount;
  return { name, kind, host, share, username: mount.username ?? "", password: "", readOnly, autoMount };
}

/** A folder name from the share when the user left the name empty: `/srv/photos` → `photos`. */
export function suggestName(form: MountForm): string {
  return form.share.split(/[\\/]/).filter(Boolean).pop() ?? form.host;
}

/** Field problems worth catching before a round trip; empty when the form can be sent. */
export function checkForm(form: MountForm, editing: boolean): FormErrors {
  const errors: FormErrors = {};
  if (!/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(form.host.trim())) errors.host = "settings.storage.form.error.host";
  if (form.share.trim() === "") errors.share = "settings.storage.form.error.share";
  else if (form.kind === "nfs" && !form.share.trim().startsWith("/")) errors.share = "settings.storage.form.error.nfsPath";
  if (form.kind === "smb" && form.username.trim() === "" && form.password !== "") errors.username = "settings.storage.form.error.passwordWithoutUser";
  if (!editing && form.name.trim() === "" && suggestName(form) === "") errors.name = "settings.storage.form.error.name";
  return errors;
}

/** Body of POST: trimmed, credentials only for SMB, the name suggested when left empty. */
export function toCreateRequest(form: MountForm): CreateRemoteMountRequest {
  const smbUser = form.kind === "smb" ? form.username.trim() : "";
  return {
    name: form.name.trim() || suggestName(form),
    kind: form.kind,
    host: form.host.trim(),
    share: form.share.trim(),
    ...(smbUser ? { username: smbUser } : {}),
    ...(smbUser && form.password ? { password: form.password } : {}),
    readOnly: form.readOnly,
    autoMount: form.autoMount,
  };
}

/** Body of PATCH: only the fields that changed; `username: ""` switches to guest access. */
export function toUpdateRequest(form: MountForm, original: RemoteMountDto): UpdateRemoteMountRequest {
  const before = formFromMount(original);
  const patch: UpdateRemoteMountRequest = {};
  if (form.name.trim() !== before.name) patch.name = form.name.trim();
  if (form.host.trim() !== before.host) patch.host = form.host.trim();
  if (form.share.trim() !== before.share) patch.share = form.share.trim();
  if (form.kind === "smb" && form.username.trim() !== before.username) patch.username = form.username.trim();
  if (form.kind === "smb" && form.username.trim() !== "" && form.password !== "") patch.password = form.password;
  if (form.readOnly !== before.readOnly) patch.readOnly = form.readOnly;
  if (form.autoMount !== before.autoMount) patch.autoMount = form.autoMount;
  return patch;
}
