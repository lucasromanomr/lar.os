// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { type MessageKey, t } from "@/i18n";
import { PasswordDialog } from "./PasswordDialog";

function open(onSave = vi.fn(async () => null as MessageKey | null)) {
  const onClose = vi.fn();
  render(<PasswordDialog username="lucas" onClose={onClose} onSave={onSave} />);
  const fill = (password: string, repeat: string) => {
    fireEvent.change(screen.getByLabelText(t("settings.sharing.password.new")), { target: { value: password } });
    fireEvent.change(screen.getByLabelText(t("settings.sharing.password.repeat")), { target: { value: repeat } });
  };
  const save = () => act(async () => void fireEvent.click(screen.getByRole("button", { name: t("settings.sharing.save") })));
  return { fill, save, onSave, onClose };
}

describe("PasswordDialog", () => {
  it("checks length and the repeat before sending anything", async () => {
    const { fill, save, onSave } = open();
    fill("short", "short");
    await save();
    expect(screen.getByRole("alert").textContent).toBe(t("settings.sharing.error.passwordLength"));
    fill("long enough", "long enougj");
    await save();
    expect(screen.getByRole("alert").textContent).toBe(t("settings.sharing.error.passwordMismatch"));
    expect(onSave).not.toHaveBeenCalled();
  });

  it("saves a valid password and closes", async () => {
    const { fill, save, onSave, onClose } = open();
    fill("long enough", "long enough");
    await save();
    expect(onSave).toHaveBeenCalledWith("long enough");
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("stays open with the server's reason when saving fails", async () => {
    const { fill, save, onClose } = open(vi.fn(async () => "settings.sharing.error.sambaMissing" as MessageKey | null));
    fill("long enough", "long enough");
    await save();
    expect(screen.getByRole("alert").textContent).toBe(t("settings.sharing.error.sambaMissing"));
    expect(onClose).not.toHaveBeenCalled();
  });
});
