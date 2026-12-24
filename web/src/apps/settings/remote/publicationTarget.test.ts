import { expect, it } from "vitest";
import type { RouteDto } from "@/api/generated/RouteDto";
import { publicationTarget } from "./publicationTarget";

const route: RouteDto = { id: 1, appId: "notes", hostname: "notes.example.com", target: "http://127.0.0.1:8080", gate: true, enabled: false };

it("distinguishes a missing route from an unchecked list, a disabled route and a LarOS name", () => {
  expect(publicationTarget(1, [])).toEqual({ key: "settings.remote.publications.appMissing" });
  expect(publicationTarget(1, null)).toEqual({ key: "settings.remote.publications.appUnknown" });
  expect(publicationTarget(1, [route])).toEqual({ name: "notes" });
  expect(publicationTarget(1, [{ ...route, appId: null }])).toEqual({ name: route.hostname });
  expect(publicationTarget(null, null)).toEqual({ key: "settings.remote.publications.self" });
});
