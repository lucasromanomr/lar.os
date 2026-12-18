// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AppSettingsDto, JobDto } from "@/api/appJobs";
import { ApiError } from "@/api/client";
import { queuedJob } from "@/lib/appJobs/queued";
import { ImageTagsSection } from "./ImageTagsSection";

const api = vi.hoisted(() => ({ saveSettings: vi.fn(), jobs: new Map<string, JobDto>() }));
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));
vi.mock("@/lib/appJobs/useAppEvents", () => ({ useAppEvents: () => ({ jobs: api.jobs }) }));

const file = { service: "web", imageTag: "latest", restart: null, network: "default" as const, memory: null, env: [], labels: [], binds: [] };
const settings: AppSettingsDto = {
  autoUpdate: false, openInWindow: false, restart: "file", memoryMib: null, readOnly: [], network: "default", gpu: "none", imagePolicy: "follow",
  displayName: null, iconUrl: null, ports: [], env: [], volumes: [], labels: [], binds: [], services: ["web", "db", "cache"], notes: null,
  filePorts: [], fileServices: [file, { ...file, service: "db", imageTag: "15" }, { ...file, service: "cache", imageTag: null }],
  imageTags: [{ service: "db", tag: "16" }],
};
const props = { settings, appId: "photos", busy: false, onSaved: vi.fn(), onRuntime: vi.fn() };
const save = () => screen.getByRole("button", { name: "Save" }) as HTMLButtonElement;
const field = () => screen.getByLabelText("Image tag for web") as HTMLInputElement;
const type = (value: string) => fireEvent.change(field(), { target: { value } });

beforeEach(() => {
  vi.clearAllMocks();
  api.jobs.clear();
});

describe("ImageTagsSection", () => {
  it("distinguishes inherited and custom tags, locks unsupported images and lets one service inherit again", async () => {
    const next = { ...settings, imageTags: [] };
    api.saveSettings.mockResolvedValue({ settings: next, job: null });
    const form = render(<ImageTagsSection {...props} />);
    expect(field().placeholder).toBe("latest");
    expect(field().value).toBe("");
    expect(screen.queryByLabelText("Image tag for cache")).toBeNull();
    expect(save().disabled).toBe(true);
    type("registry:tag");
    expect(field().getAttribute("aria-invalid")).toBe("true");
    expect(save().disabled).toBe(true);
    type("");
    fireEvent.click(screen.getByRole("button", { name: "Use Compose for db" }));
    fireEvent.click(save());
    expect(api.saveSettings).toHaveBeenCalledWith("photos", { imageTags: [] });
    await waitFor(() => expect(props.onSaved).toHaveBeenCalledWith(next));
    form.rerender(<ImageTagsSection {...props} settings={next} />);
    expect(screen.getByRole("status").textContent).toBe("Settings saved");
    type("1.5");
    expect(screen.queryByText("Settings saved")).toBeNull();
  });

  it("requires unpinning the build in Runtime before editing", () => {
    render(<ImageTagsSection {...props} settings={{ ...settings, imagePolicy: "pinned" }} />);
    expect(field().disabled).toBe(true);
    expect(save().disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Runtime" }));
    expect(props.onRuntime).toHaveBeenCalledOnce();
  });

  it("preserves the draft and translates a refused change", async () => {
    api.saveSettings.mockRejectedValue(new ApiError(400, "app_image_tag_invalid", "raw", { service: "web" }));
    render(<ImageTagsSection {...props} />);
    type("1.5");
    fireEvent.click(save());
    expect((await screen.findByRole("alert")).textContent).toBe("Enter a valid Docker tag for web.");
    expect(field().value).toBe("1.5");
    expect(save().disabled).toBe(false);
  });

  it.each([
    { phase: "done", code: null, outcome: "Settings saved" },
    { phase: "failed", code: "app_settings_rolled_back", outcome: "previous ones are back" },
    { phase: "failed", code: "app_image_tag_pull_failed", outcome: "Check the tag and your connection" },
  ] as const)("waits for the matching job to finish with $phase ($code)", async ({ phase, code, outcome }) => {
    const ticket = { appId: "photos", jobId: 12 };
    const job = queuedJob(ticket, "reconfigure");
    const next = { ...settings, imageTags: [...settings.imageTags, { service: "web", tag: "1.5" }] };
    api.jobs.set("photos", { ...job, id: 11, phase: "done" });
    api.saveSettings.mockResolvedValue({ settings: next, job: ticket });
    const form = render(<ImageTagsSection {...props} />);
    type("1.5");
    fireEvent.click(save());
    expect(screen.getByRole("status").textContent).toBe("Saving…");
    await waitFor(() => expect(props.onSaved).toHaveBeenCalledWith(next));
    expect(api.saveSettings).toHaveBeenCalledWith("photos", { imageTags: next.imageTags });
    expect(screen.queryByText("Settings saved")).toBeNull();
    api.jobs.set("photos", { ...job, phase: "pulling", progress: 0.5 });
    form.rerender(<ImageTagsSection {...props} settings={next} busy />);
    expect(screen.getByRole("progressbar", { name: "Downloading" }).getAttribute("aria-valuenow")).toBe("50");
    expect(screen.queryByText("Settings saved")).toBeNull();
    api.jobs.set("photos", { ...job, phase, errorCode: code });
    form.rerender(<ImageTagsSection {...props} settings={phase === "done" ? next : settings} />);
    expect(field().value).toBe(phase === "done" ? "1.5" : "");
    expect(screen.getByRole(phase === "done" ? "status" : "alert").textContent)
      .toContain(outcome);
  });
});
