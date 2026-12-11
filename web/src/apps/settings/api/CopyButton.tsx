import { useState } from "react";
import { Button } from "@/design";
import { Check, Copy } from "@/design/icons";
import { t } from "@/i18n";

/** Copies `text` to the clipboard and says so on the button. */
export function CopyButton({ text, label }: { text: string; label: string }) {
  const [copied, setCopied] = useState(false);
  const copy = () => void navigator.clipboard?.writeText(text).then(() => setCopied(true));
  return (
    <Button icon={copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />} onClick={copy}>
      {copied ? t("settings.api.copied") : label}
    </Button>
  );
}
