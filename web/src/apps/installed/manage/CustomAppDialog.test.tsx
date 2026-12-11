// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ConvertedAppDto } from "@/api/appJobs";
import { ApiError } from "@/api/client";
import { CustomAppDialog } from "./CustomAppDialog";

const api = vi.hoisted(() => ({ convert: vi.fn(), custom: vi.fn() }));
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));

const converted: ConvertedAppDto = {
  compose: "services:\n  web:\n    image: nginx\n    ports: ['8080:80']\n",
  warnings: ["--rm is ignored"],
  preview: {
    appId: "web",
    name: "Web",
    supported: true,
    installed: false,
    webPort: 8080,
    permissions: { hostNetwork: false, privileged: true, hostProcesses: false, dockerSocket: false, devices: [], capabilities: [], sharedFolders: [], systemPaths: [], securityOptions: [], elevated: true },
    ports: [{ service: "web", port: 8080, target: 80, protocol: "tcp", hostPort: 8080, inUse: true, suggestion: 8081 }],
    notes: null,
    env: [],
  },
};

const open = () => render(<CustomAppDialog open onOpenChange={vi.fn()} onStarted={vi.fn()} />);

afterEach(() => vi.clearAllMocks());

describe("CustomAppDialog", () => {
  it("checks the source before calling the server", () => {
    open();
    fireEvent.click(screen.getByRole("radio", { name: "Link" }));
    fireEvent.change(screen.getByLabelText("Link to a Compose file"), { target: { value: "http://example.com/c.yml" } });
    fireEvent.click(screen.getByRole("button", { name: "Review" }));
    expect(screen.getByRole("alert").textContent).toContain("https://");
    expect(api.convert).not.toHaveBeenCalled();
  });

  it("converts a docker run command and shows the review", async () => {
    api.convert.mockResolvedValue(converted);
    open();
    fireEvent.click(screen.getByRole("radio", { name: "docker run" }));
    fireEvent.change(screen.getByLabelText("docker run command"), { target: { value: "docker run --rm -p 8080:80 nginx" } });
    fireEvent.click(screen.getByRole("button", { name: "Review" }));
    await screen.findByText("--rm is ignored");
    expect(api.convert).toHaveBeenCalledWith({ kind: "dockerRun", command: "docker run --rm -p 8080:80 nginx" });
    expect((screen.getByLabelText("ID") as HTMLInputElement).value).toBe("web");
    expect((screen.getByLabelText("Web port") as HTMLInputElement).value).toBe("8080");
    expect(screen.getByText("In use: change it in the file")).toBeTruthy();
  });

  it("installs an elevated file only once its permissions are allowed, and sends them back", async () => {
    api.convert.mockResolvedValue(converted);
    api.custom.mockResolvedValue({ jobId: 1, appId: "web" });
    open();
    fireEvent.change(screen.getByLabelText("Docker Compose file"), { target: { value: converted.compose } });
    fireEvent.click(screen.getByRole("button", { name: "Review" }));
    const install = (await screen.findByRole("button", { name: "Install" })) as HTMLButtonElement;
    expect(install.disabled).toBe(true);
    fireEvent.click(screen.getByRole("switch", { name: "Allow these permissions" }));
    expect(install.disabled).toBe(false);
    fireEvent.click(install);
    await waitFor(() => expect(api.custom).toHaveBeenCalled());
    expect(api.custom.mock.calls[0]?.[0]).toMatchObject({ id: "web", approved: converted.preview.permissions });
  });

  it("explains a refused conversion in the person's language", async () => {
    api.convert.mockRejectedValue(
      new ApiError(400, "custom_flags_unsupported", "unsupported options: --sysctl", { flags: "--sysctl" }),
    );
    open();
    fireEvent.click(screen.getByRole("radio", { name: "docker run" }));
    fireEvent.change(screen.getByLabelText("docker run command"), { target: { value: "docker run --sysctl a=b nginx" } });
    fireEvent.click(screen.getByRole("button", { name: "Review" }));
    await waitFor(() => expect(screen.getByRole("alert").textContent).toBe("Unsupported options: --sysctl."));
  });
});
