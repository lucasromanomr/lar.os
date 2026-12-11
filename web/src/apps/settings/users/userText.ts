import type { RoleDto } from "@/api/generated/RoleDto";
import type { UserDto } from "@/api/generated/UserDto";
import type { MessageKey } from "@/i18n";
import { shownName } from "../account/profileText";

/** Translation key of a role's name. */
export function roleKey(role: RoleDto): MessageKey {
  return role === "admin" ? "settings.users.role.admin" : "settings.users.role.member";
}

/** Administrators first, then by shown name in the user's language. */
export function sortUsers(users: readonly UserDto[], locale: string): UserDto[] {
  const collator = new Intl.Collator(locale, { sensitivity: "base" });
  return [...users].sort((a, b) => (a.role === b.role ? collator.compare(shownName(a), shownName(b)) : a.role === "admin" ? -1 : 1));
}

/** The other role, for the menu's "Make administrator" / "Make member". */
export function otherRole(role: RoleDto): RoleDto {
  return role === "admin" ? "member" : "admin";
}
