import { type MouseEvent, useState } from "react";
import { Button } from "@/design";
import { Check, Copy } from "@/design/icons";
import { t } from "@/i18n";
import { copyText } from "@/lib/clipboard/copyText";

/** Copies `text` to the clipboard (also on plain HTTP) and says on the button how it went. */
export function CopyButton({ text, label }: { text: string; label: string }) {
  const [state, setState] = useState<"idle" | "copied" | "failed">("idle");
  const copy = (event: MouseEvent<HTMLButtonElement>) => {
    void copyText(text, event.currentTarget).then((ok) => setState(ok ? "copied" : "failed"));
  };
  const copied = state === "copied";
  return (
    <Button icon={copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />} onClick={copy}>
      {copied ? t("settings.api.copied") : state === "failed" ? t("settings.api.copyFailed") : label}
    </Button>
  );
}
