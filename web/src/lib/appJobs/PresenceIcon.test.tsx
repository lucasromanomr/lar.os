// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { JobIcon } from "./PresenceIcon";
import { queuedJob } from "./queued";

describe("JobIcon", () => {
  it("starts without a fabricated percent, follows the measured download and clears when done", () => {
    const job = queuedJob({ jobId: 5, appId: "notes" }, "install");
    const view = render(<JobIcon job={job}>Notes</JobIcon>);
    expect(screen.getByRole("progressbar", { name: "Installing" }).hasAttribute("aria-valuenow")).toBe(false);
    view.rerender(<JobIcon job={{ ...job, phase: "pulling", progress: 0.432 }}>Notes</JobIcon>);
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("43");
    view.rerender(<JobIcon job={{ ...job, phase: "done", progress: 1 }}>Notes</JobIcon>);
    expect(screen.queryByRole("progressbar")).toBeNull();
    expect(screen.getByText("Notes")).toBeDefined();
  });
});
