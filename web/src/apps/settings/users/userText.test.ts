import { describe, expect, it } from "vitest";
import type { UserDto } from "@/api/generated/UserDto";
import { otherRole, roleKey, sortUsers } from "./userText";

const user = (id: number, username: string, role: UserDto["role"], displayName: string | null = null): UserDto =>
  ({ id, username, role, displayName, avatarUpdatedAt: null, createdAt: "2026-12-11T00:00:00Z" });

describe("users text", () => {
  it("sorts administrators first, then by name", () => {
    const sorted = sortUsers([user(3, "pedro", "member"), user(2, "zed", "admin"), user(4, "ana", "member", "Álvaro")], "pt-BR");
    expect(sorted.map((u) => u.id)).toEqual([2, 4, 3]);
  });

  it("names and flips roles", () => {
    expect(roleKey("admin")).toBe("settings.users.role.admin");
    expect(otherRole("member")).toBe("admin");
  });
});
