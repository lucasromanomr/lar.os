import { useRef, useState } from "react";
import type { Link } from "@/api/links";
import { Button, Dialog, TextField } from "@/design";
import { t } from "@/i18n";
import { useFeedback } from "../notifications/ShellToasts";
import { LinkDialog } from "./LinkDialog";
import { removeLink } from "./linksStore";
import { linkAddress } from "./openLink";

type Action = "copy" | "edit" | "remove";
export type LinkAction = (link: Link, action: Action) => void;
type Prompt = { action: "new" } | { action: "edit" | "remove"; link: Link } | { action: "copy"; address: string };

/** Keep the prompt outside the menu so closing a tile's menu never dismisses it. */
export function useLinkActions() {
  const [prompt, setPrompt] = useState<Prompt | null>(null);
  const feedback = useFeedback();
  const revision = useRef(0);

  function show(next: Prompt | null) {
    revision.current++;
    setPrompt(next);
  }

  async function copy(link: Link) {
    const address = linkAddress(link);
    if (!address) return;
    const current = ++revision.current;
    try {
      await navigator.clipboard.writeText(address);
      if (current === revision.current) feedback({ title: t("links.copied"), subtitle: t("links.title.plural") });
    } catch {
      if (current === revision.current) show({ action: "copy", address });
    }
  }

  const run: LinkAction = (link, action) => {
    if (action === "copy") void copy(link);
    else show({ action, link });
  };
  const close = () => show(null);
  function dialog() {
    if (!prompt) return null;
    if (prompt.action === "remove") return <RemoveShortcut link={prompt.link} onClose={close} />;
    if (prompt.action !== "copy") return <LinkDialog link={prompt.action === "edit" ? prompt.link : undefined} onClose={close} />;
    return (
      <Dialog open title={t("links.copy")} description={t("links.copyManual")}
        onOpenChange={(open) => !open && close()} actions={<Button onClick={close}>{t("common.close")}</Button>}>
        <TextField readOnly label={t("links.url")} value={prompt.address} onFocus={(event) => event.currentTarget.select()} />
      </Dialog>
    );
  }
  return { run, add: () => show({ action: "new" }), dialog: dialog() };
}

function RemoveShortcut({ link, onClose }: { link: Link; onClose: () => void }) {
  const [status, setStatus] = useState<"idle" | "pending" | "failed">("idle");
  const busy = status === "pending";
  const feedback = useFeedback();
  async function confirm() {
    if (busy) return;
    setStatus("pending");
    try {
      await removeLink(link.id);
      feedback({ title: t("links.removed"), subtitle: t("links.title.plural") });
      onClose();
    } catch {
      setStatus("failed");
    }
  }
  return (
    <Dialog open title={t("links.removeTitle", { name: link.title })} description={t("links.removeHint")}
      onOpenChange={(open) => !open && !busy && onClose()}
      actions={
        <>
          <Button disabled={busy} onClick={onClose}>{t("common.cancel")}</Button>
          <Button disabled={busy} variant="danger" onClick={() => void confirm()}>
            {t(busy ? "links.removing" : "links.remove")}
          </Button>
        </>
      }>
      {status === "failed" && <span role="alert">{t("links.removeFailed")}</span>}
    </Dialog>
  );
}
