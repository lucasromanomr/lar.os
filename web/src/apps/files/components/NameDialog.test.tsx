// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { NameDialog } from "./NameDialog";

const report = { path: "Docs/report.pdf", name: "report.pdf", kind: "file", sizeBytes: 1, modified: "" } as FileEntry;

function open(state: Parameters<typeof NameDialog>[0]["state"], onSubmit = vi.fn(async () => null as string | null)) {
  render(<NameDialog state={state} onClose={vi.fn()} onSubmit={onSubmit} />);
  const field = screen.getByRole("textbox");
  const type = (value: string) => fireEvent.change(field, { target: { value } });
  const save = () => screen.getByRole("button", { name: state.mode === "rename" ? t("files.dialog.save") : t("files.dialog.create") });
  return { field, type, save, onSubmit };
}

describe("NameDialog", () => {
  it("creates a folder with the typed name", async () => {
    const { type, save, onSubmit } = open({ mode: "newFolder" });
    type("Photos 2026");
    await act(async () => void fireEvent.click(save()));
    expect(onSubmit).toHaveBeenCalledWith("Photos 2026");
  });

  it("refuses names the server would refuse, saying why", () => {
    const { type, save } = open({ mode: "newFolder" });
    type("a/b");
    expect(save()).toHaveProperty("disabled", true);
    expect(screen.getByText(t("files.name.slash"))).toBeTruthy();
    type("..");
    expect(screen.getByText(t("files.name.dots"))).toBeTruthy();
    type("");
    expect(save()).toHaveProperty("disabled", true);
  });

  it("cannot save a rename that changes nothing", () => {
    const { type, save } = open({ mode: "rename", entry: report });
    expect(save()).toHaveProperty("disabled", true);
    type("summary.pdf");
    expect(save()).toHaveProperty("disabled", false);
  });

  it("shows the server's answer until the name is edited", async () => {
    const onSubmit = vi.fn(async () => "That name is taken" as string | null);
    const { type, save } = open({ mode: "rename", entry: report }, onSubmit);
    type("taken.pdf");
    await act(async () => void fireEvent.click(save()));
    expect(screen.getByText("That name is taken")).toBeTruthy();
    type("free.pdf");
    expect(screen.queryByText("That name is taken")).toBeNull();
  });
});
