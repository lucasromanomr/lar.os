import { useState } from "react";
import type { ChannelDto } from "@/api/generated/ChannelDto";
import { notificationsApi } from "@/api/notifications";
import { Button, Dialog, Select, TextField } from "@/design";
import { t } from "@/i18n";
import { errorMessageKey } from "../errorMessage";
import { ApiError } from "@/api/client";
import { type ChannelForm, EMPTY_CHANNEL, FORMATS, KINDS, LEVELS, channelInput } from "./form";
import styles from "./Notifications.module.css";

type Props = { onClose: () => void; onAdded: (channel: ChannelDto) => void };

/** Name, kind and level, then the fields that kind needs. Telegram first: the easiest on a phone. */
export function AddChannelDialog({ onClose, onAdded }: Props) {
  const [form, setForm] = useState<ChannelForm>(EMPTY_CHANNEL);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const set = (change: Partial<ChannelForm>) => setForm((f) => ({ ...f, ...change }));
  const input = channelInput(form);

  const save = async () => {
    if (!input) return;
    setBusy(true);
    setError(null);
    try {
      onAdded(await notificationsApi.addChannel(input));
      onClose();
    } catch (cause) {
      setError(t(errorMessageKey(cause), cause instanceof ApiError ? cause.params : undefined));
    } finally {
      setBusy(false);
    }
  };

  const kinds = KINDS.map((value) => ({ value, label: t(`settings.notifications.kind.${value}`) }));
  const levels = LEVELS.map((value) => ({ value, label: t(`settings.notifications.level.${value}`) }));
  const formats = FORMATS.map((value) => ({ value, label: t(`settings.notifications.format.${value}`) }));
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("settings.notifications.add")}
      actions={<>
        <Button variant="plain" onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" disabled={!input || busy} onClick={() => void save()}>{t("settings.notifications.save")}</Button>
      </>}>
      <div className={styles.form}>
        <TextField label={t("settings.notifications.name")} placeholder={t("settings.notifications.namePlaceholder")} maxLength={64}
          value={form.name} onChange={(e) => set({ name: e.target.value })} />
        <Select label={t("settings.notifications.kind")} options={kinds} value={form.kind} onChange={(kind) => set({ kind })} />
        {form.kind === "telegram" && <>
          <TextField label={t("settings.notifications.botToken")} placeholder="123456:ABC…" autoComplete="off" spellCheck={false}
            value={form.botToken} onChange={(e) => set({ botToken: e.target.value })} />
          <TextField label={t("settings.notifications.chatId")} placeholder="-1001234567890" spellCheck={false}
            value={form.chatId} onChange={(e) => set({ chatId: e.target.value })} />
          <p className={styles.hint}>{t("settings.notifications.telegramHint")}</p>
        </>}
        {form.kind === "email" && (
          <TextField label={t("settings.notifications.email")} type="email" autoComplete="email" value={form.email} onChange={(e) => set({ email: e.target.value })} />
        )}
        {form.kind === "webhook" && <>
          <TextField label={t("settings.notifications.url")} type="url" placeholder="https://" spellCheck={false}
            value={form.url} onChange={(e) => set({ url: e.target.value })} />
          <Select label={t("settings.notifications.format")} options={formats} value={form.format} onChange={(format) => set({ format })} />
        </>}
        <Select label={t("settings.notifications.minLevel")} options={levels} value={form.minLevel} onChange={(minLevel) => set({ minLevel })} />
        {error && <p className={styles.error} role="alert">{error}</p>}
      </div>
    </Dialog>
  );
}
