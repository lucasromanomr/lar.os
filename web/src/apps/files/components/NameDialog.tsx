import { useId, useState, type FormEvent } from "react";
import { Button, Dialog, TextField } from "@/design";
import { t } from "@/i18n";
import type { NameDialogState } from "../hooks/useFileActions";
import { nameProblemText } from "../lib/messages";
import { nameProblem, stemLength } from "../lib/path";

export type NameDialogProps = {
  state: NonNullable<NameDialogState>;
  onClose: () => void;
  /** Resolves to an error sentence to show, or null when done. */
  onSubmit: (name: string) => Promise<string | null>;
};

/** Asks for a name: "New Folder", "New Text File" or "Rename". Validates like the server before sending. */
export function NameDialog({ state, onClose, onSubmit }: NameDialogProps) {
  const initial = state.mode === "rename" ? state.entry.name : state.mode === "newText" ? t("files.dialog.untitledText") : t("files.dialog.untitledFolder");
  const title = state.mode === "rename" ? t("files.dialog.renameTitle", { name: initial }) : state.mode === "newText" ? t("files.dialog.newTextTitle") : t("files.dialog.newFolderTitle");
  const [name, setName] = useState(initial);
  const [serverError, setServerError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const formId = useId();
  const problem = nameProblem(name);
  const unchanged = state.mode === "rename" && name === initial;

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (problem || unchanged || busy) return;
    setBusy(true);
    setServerError(await onSubmit(name));
    setBusy(false);
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={title}
      actions={
        <>
          <Button onClick={onClose}>{t("files.dialog.cancel")}</Button>
          <Button variant="primary" type="submit" form={formId} disabled={Boolean(problem) || unchanged || busy}>
            {state.mode === "rename" ? t("files.dialog.save") : t("files.dialog.create")}
          </Button>
        </>
      }
    >
      <form id={formId} onSubmit={submit}>
        <TextField
          label={t("files.dialog.name")}
          hideLabel
          value={name}
          autoFocus
          spellCheck={false}
          autoComplete="off"
          onFocus={(event) => event.currentTarget.setSelectionRange(0, stemLength(event.currentTarget.value))}
          onChange={(event) => {
            setName(event.currentTarget.value);
            setServerError(null);
          }}
          error={serverError ?? (problem && name !== "" ? nameProblemText(problem) : undefined)}
        />
      </form>
    </Dialog>
  );
}
