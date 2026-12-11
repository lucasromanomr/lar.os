// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { PlannedEnvDto } from "@/api/appJobs";
import { initialEnv } from "./env";
import { EnvFields } from "./EnvFields";

const rows: PlannedEnvDto[] = [
  { services: ["web"], name: "TZ", value: "UTC", need: "set", description: null },
  { services: ["web", "worker"], name: "TOKEN", value: "", need: "missing", description: { en: "Access token", ptBr: null } },
  { services: ["web"], name: "JWT_SECRET", value: "", need: "generated", description: null },
];

describe("EnvFields", () => {
  it("shows the variables that need a look, with their hints, and folds the rest", () => {
    const { container } = render(<EnvFields rows={rows} choices={initialEnv(rows)} onChange={() => {}} />);
    const token = screen.getByLabelText("TOKEN");
    const hint = document.getElementById(token.getAttribute("aria-describedby") ?? "");
    expect(hint?.textContent).toContain("Access token");
    expect(hint?.textContent).toContain("Used by web, worker.");
    expect(hint?.textContent).toContain("may need a value");
    expect(screen.getByText(/random secret/)).toBeTruthy();
    expect(container.querySelector("details summary")?.textContent).toBe("Other variables (1)");
    expect((screen.getByLabelText("TZ") as HTMLInputElement).value).toBe("UTC");
  });

  it("reports every edit by row", () => {
    const onChange = vi.fn();
    render(<EnvFields rows={rows} choices={initialEnv(rows)} onChange={onChange} />);
    fireEvent.change(screen.getByLabelText("TOKEN"), { target: { value: "abc" } });
    expect(onChange).toHaveBeenCalledWith({ "0": "UTC", "1": "abc", "2": "" });
  });
});
