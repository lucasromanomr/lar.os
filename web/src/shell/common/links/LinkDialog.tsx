import { type FormEvent, useId, useState } from "react";
import { ApiError } from "@/api/client";
import type { Link } from "@/api/links";
import { addressBarVisible } from "@/apps/web/addressBar";
import { shortcutWindowId } from "@/apps/web/windowIds";
import { Button, Dialog, Select, TextField, Toggle } from "@/design";
import { t } from "@/i18n";
import { linkOpening, modes, type Opening } from "./linkOpening";
import { LinkIconField } from "./LinkIconField";
import { type LinkIconKind, normalizeUrl } from "./linkVisual";
import { addLink, updateLink } from "./linksStore";
import styles from "./Links.module.css";

type Props = {
  /** The link being edited; none adds a new one. */
  link?: Link;
  onClose: () => void;
};

/** Server answers shown as text the user can act on; the English `error` is never shown. */
function errorText(error: unknown): string {
  if (error instanceof ApiError && error.code === "invalid") return t("links.error.invalid");
  if (error instanceof ApiError && error.code === "conflict") return t("links.error.full");
  return t("links.error.generic");
}

/** Add or edit a link shortcut: a name, an address (a bare host gets https://) and its picture. */
export function LinkDialog({ link, onClose }: Props) {
  const formId = useId();
  const [title, setTitle] = useState(link?.title ?? "");
  const [url, setUrl] = useState(link?.url ?? "");
  const [icon, setIcon] = useState<LinkIconKind>((link?.icon as LinkIconKind | undefined) ?? "favicon");
  const [iconUrl, setIconUrl] = useState(link?.iconUrl ?? "");
  const [opening, setOpening] = useState<Opening>(() => linkOpening(link));
  const [bar, setBar] = useState(() => !link || addressBarVisible(shortcutWindowId(link.id)));
  const [error, setError] = useState<string>();
  const [saving, setSaving] = useState(false);

  const save = async (event: FormEvent) => {
    event.preventDefault();
    setSaving(true);
    setError(undefined);
    const input = { title: title.trim(), url: normalizeUrl(url), icon, ...(icon === "image" ? { iconUrl: normalizeUrl(iconUrl) } : {}) };
    try {
      const visible = opening === "window" ? bar : undefined;
      await (link ? updateLink(link.id, input, opening, visible) : addLink(input, opening, visible));
      onClose();
    } catch (caught) {
      setError(errorText(caught));
      setSaving(false);
    }
  };

  return (
    <Dialog
      open
      // While a save runs the dialog stays open, so its answer can never close a newer one.
      onOpenChange={(open) => !open && !saving && onClose()}
      title={t(link ? "links.edit" : "links.add")}
      description={t("links.hint")}
      actions={
        <>
          <Button onClick={onClose} disabled={saving}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" form={formId} disabled={saving || !title.trim() || !url.trim() || (icon === "image" && !iconUrl.trim())}>
            {t(link ? "common.save" : "links.addButton")}
          </Button>
        </>
      }
    >
      <form id={formId} className={styles.form} onSubmit={(event) => void save(event)}>
        <TextField label={t("links.title")} value={title} maxLength={40} required autoFocus onChange={(e) => setTitle(e.currentTarget.value)} />
        <TextField
          label={t("links.url")}
          value={url}
          inputMode="url"
          autoCapitalize="off"
          autoCorrect="off"
          spellCheck={false}
          placeholder="http://192.168.1.1"
          required
          error={error}
          onChange={(e) => setUrl(e.currentTarget.value)}
        />
        <div className={styles.iconField}>
          <Select label={t("links.opening")} value={opening} onChange={setOpening} disabled={saving}
            options={modes.map((value) => ({ value, label: t(`links.opening.${value}`) }))} />
          {opening === "window" && (
            <label className={styles.iconRow}>
              <span className={styles.iconChoice}>{t("webPage.addressBar")}</span>
              <Toggle label={t("webPage.addressBar")} checked={bar} onChange={setBar} disabled={saving} />
            </label>
          )}
          {opening !== "tab" && <p className={styles.iconHint}>{t(`links.opening.hint.${opening}`)}</p>}
        </div>
        <LinkIconField url={url} icon={icon} onIcon={setIcon} iconUrl={iconUrl} onIconUrl={setIconUrl} />
      </form>
    </Dialog>
  );
}
