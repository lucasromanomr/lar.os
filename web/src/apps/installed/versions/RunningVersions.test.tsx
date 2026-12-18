// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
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
    expect(screen.getByText("New build of latest available (sha256:9f8e7d6c)")).toBeTruthy();
  });

  it("opens image tag settings from the running version", async () => {
    api.versions.mockResolvedValue({ pinned: false, services: [base] });
    const onTags = vi.fn();
    render(<RunningVersions appId="web" refresh="" onTags={onTags} />);
    fireEvent.click(await screen.findByRole("button", { name: "Image tags" }));
    expect(onTags).toHaveBeenCalledOnce();
  });

  it("shows a fixed version, the version on offer and pins", async () => {
    const fixed = { ...base, tag: "1.2.3", moving: false, currentVersion: "1.2.3", kind: "version" as const, availableVersion: "1.3.0" };
    show({ pinned: true, services: [fixed, { ...base, service: "cache", pinned: true }] });
    expect(await screen.findByText("1.2.3")).toBeTruthy();
    expect(screen.getByText("Update to 1.3.0")).toBeTruthy();
    expect(screen.getByText("Pinned · cache · nginx:latest")).toBeTruthy();
  });
});
