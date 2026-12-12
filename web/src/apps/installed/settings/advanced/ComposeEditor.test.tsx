// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { JobDto } from "@/api/appJobs";
import { queuedJob } from "@/lib/appJobs/queued";
import { ComposeEditor } from "./ComposeEditor";

const api = vi.hoisted(() => ({ compose: vi.fn(), saveCompose: vi.fn(), resetCompose: vi.fn(), jobs: new Map<string, JobDto>() }));
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));
vi.mock("@/lib/appJobs/useAppEvents", () => ({ useAppEvents: () => ({ jobs: api.jobs }) }));

describe("ComposeEditor", () => {
  it.each(["save", "reset"])("keeps the editor until the %s finishes, then reloads the file", async (action) => {
    const yaml = "services: {}";
    const change = "services: {web: {image: example/web}}";
    const ticket = { appId: "photos", jobId: 22 };
    const job = queuedJob(ticket, "reconfigure");
    api.jobs.set("photos", job);
    api.compose.mockReset().mockResolvedValueOnce({ yaml, edited: true }).mockResolvedValueOnce({ yaml: change, edited: action === "save" });
    api.saveCompose.mockResolvedValue(ticket);
    api.resetCompose.mockResolvedValue(ticket);
    const form = render(<ComposeEditor appId="photos" busy={false} refresh="" />);
    const field = await screen.findByLabelText("Compose file") as HTMLTextAreaElement;
    if (action === "save") fireEvent.change(field, { target: { value: change } });
    fireEvent.click(screen.getByRole("button", { name: action === "save" ? "Save" : "Back to the original" }));
    await screen.findByRole("progressbar");
    form.rerender(<ComposeEditor appId="photos" busy refresh="22:starting" />);
    expect(field.disabled).toBe(true);
    expect(api.compose).toHaveBeenCalledTimes(1);
    expect(screen.queryByText("Settings saved")).toBeNull();
    api.jobs.set("photos", { ...job, phase: "done" });
    form.rerender(<ComposeEditor appId="photos" busy={false} refresh="22:done" />);
    await waitFor(() => expect((screen.getByLabelText("Compose file") as HTMLTextAreaElement).value).toBe(change));
    expect(await screen.findByText("Settings saved")).toBeTruthy();
    expect(api.compose).toHaveBeenCalledTimes(2);
    expect((screen.getByLabelText("Compose file") as HTMLTextAreaElement).disabled).toBe(false);
  });
});
