// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AppVersionsDto, ServiceImageDto } from "@/api/appJobs";
import { RunningVersions } from "./RunningVersions";

const api = vi.hoisted(() => ({ versions: vi.fn() }));
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));

const base: ServiceImageDto = {
  service: "web",
  image: "nginx",
  tag: "latest",
  moving: true,
  pinned: false,
  currentVersion: "sha256:ab12cd34",
  currentDigest: "sha256:ab12cd34",
  builtAt: null,
  kind: null,
  availableVersion: null,
  availableDigest: null,
};

const show = (answer: AppVersionsDto) => {
  api.versions.mockResolvedValue(answer);
  render(<RunningVersions appId="web" refresh="" />);
};

describe("RunningVersions", () => {
  it("names the build of a moving tag and its new build", async () => {
    show({ pinned: false, services: [{ ...base, kind: "newBuild", availableDigest: "sha256:9f8e7d6c" }] });
    expect(await screen.findByText("latest · build sha256:ab12cd34")).toBeTruthy();
    expect(screen.getByText("New build of latest available")).toBeTruthy();
    expect(screen.getByText(/new build sha256:9f8e7d6c/)).toBeTruthy();
  });

  it("shows a fixed version, the version on offer and pins", async () => {
    const fixed = { ...base, tag: "1.2.3", moving: false, currentVersion: "1.2.3", kind: "version" as const, availableVersion: "1.3.0" };
    show({ pinned: true, services: [fixed, { ...base, service: "cache", pinned: true }] });
    expect(await screen.findByText("1.2.3")).toBeTruthy();
    expect(screen.getByText("Update to 1.3.0")).toBeTruthy();
    expect(screen.getByText("Pinned")).toBeTruthy();
  });
});
