import { expect, it } from "vitest";
import { cloudflareKeyTemplate } from "./cloudflareKeyTemplate";

it("keeps the literal account destination and prefills all four permission groups", () => {
  const template = cloudflareKeyTemplate();
  expect(template).toMatch(/^https:\/\/dash\.cloudflare\.com\/\?to=\/:account\/api-tokens&permissionGroupKeys=/);
  const params = new URL(template).searchParams;
  expect([...params.keys()]).toEqual(["to", "permissionGroupKeys", "name"]);
  expect(params.get("name")).toBe("LarOS");
  expect(JSON.parse(params.get("permissionGroupKeys") ?? "null")).toEqual([
    { key: "c07321b023e944ff818fec44d8203567", type: "edit" },
    { key: "4755a26eedb94da69e1066d98aa820be", type: "edit" },
    { key: "c8fed203ed3043cba015a93ad1616f1f", type: "read" },
    { key: "c1fde68c7bcc44588cbb6ddbc16d6480", type: "read" },
  ]);
});
