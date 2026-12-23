import { expect, it } from "vitest";
import { hostnameParts } from "./hostnameParts";

it.each([
  ["my-media-home.example.com", ["my-", "media-", "home.", "example.", "com"]],
  [".example.com", [".", "example.", "com"]],
  [`${"a".repeat(63)}.example.com`, [`${"a".repeat(63)}.`, "example.", "com"]],
])("splits %s only after dots and hyphens, keeping every character", (hostname, parts) => {
  expect(hostnameParts(hostname).map(({ text }) => text)).toEqual(parts);
  expect(parts.join("")).toBe(hostname);
});
