import { expect, it } from "vitest";
import { mockUpdates, mockVersions } from "./mockVersions";

it("shows a custom service tag in demo versions and clears a build notice for the previous tag", () => {
  const tags = [{ service: "home-brain", tag: "1.5" }];
  const result = mockVersions("home-brain", false, false, tags);
  expect(result.services[0]).toMatchObject({ tag: "1.5", currentVersion: "1.5", moving: false, kind: null });
  expect(result.services[1]).toMatchObject({ tag: "16" });
  const updates = mockUpdates(() => false, () => false, () => tags);
  expect(updates.map((update) => update.appId)).toEqual(["movie-night"]);
  expect(mockVersions("home-brain", false, false, []).services[0]).toMatchObject({ tag: "latest", moving: true });
});
