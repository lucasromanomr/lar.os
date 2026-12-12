import { useState } from "react";
import { notificationsApi } from "@/api/notifications";
import { Button, ListGroup, Select, TextField } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import type { Resource } from "../useResource";
import type { DeliveryDto } from "@/api/generated/DeliveryDto";
import { DEFAULT_PORT, type MailForm, SECURITIES, mailForm, mailInput } from "./form";
import styles from "./Notifications.module.css";

/** The SMTP server email channels send through; the saved password is never shown. */
export function MailGroup({ delivery }: { delivery: Resource<DeliveryDto> }) {
  const action = useAction();
  // Edits not saved yet; otherwise the form shows what the server has.
  const [pending, setPending] = useState<MailForm | null>(null);
  const [saved, setSaved] = useState(false);
  if (!delivery.data) return null;
  const form = pending ?? mailForm(delivery.data.smtp);

  const set = (change: Partial<MailForm>) => {
    setSaved(false);
    setPending({ ...form, ...change });
  };
  const input = mailInput(form);
  const quietHours = delivery.data.quietHours;
  const save = () => void action.run("save", async () => {
    delivery.set(await notificationsApi.saveDelivery({ smtp: input, quietHours }));
    setPending(null);
    setSaved(true);
  });
  const remove = () => void action.run("remove", async () => {
    delivery.set(await notificationsApi.saveDelivery({ smtp: null, quietHours }));
    setPending(null);
  });

  const securities = SECURITIES.map((value) => ({ value, label: t(`settings.notifications.security.${value}`) }));
  const hasPassword = delivery.data.smtp?.hasPassword ?? false;
  const footer = action.error ?? (saved ? t("settings.notifications.mailSaved") : t("settings.notifications.mailHint"));
  return (
    <ListGroup anchor="settings.notifications.mail" title={t("settings.notifications.mail")} footer={<span className={action.error ? styles.error : undefined}>{footer}</span>}>
      <li className={styles.formRow}>
        <div className={styles.grid}>
          <TextField label={t("settings.notifications.host")} placeholder="smtp.gmail.com" spellCheck={false} value={form.host} onChange={(e) => set({ host: e.target.value })} />
          <Select label={t("settings.notifications.security")} options={securities} value={form.security}
            onChange={(security) => set({ security, port: DEFAULT_PORT[security] })} />
          <TextField label={t("settings.notifications.port")} inputMode="numeric" value={form.port} onChange={(e) => set({ port: e.target.value })} />
          <TextField label={t("settings.notifications.from")} type="email" placeholder="laros@example.com" value={form.from} onChange={(e) => set({ from: e.target.value })} />
          <TextField label={t("settings.notifications.username")} autoComplete="off" value={form.username} onChange={(e) => set({ username: e.target.value })} />
          <TextField label={t("settings.notifications.password")} type="password" autoComplete="new-password"
            placeholder={hasPassword ? t("settings.notifications.passwordSaved") : ""} value={form.password} onChange={(e) => set({ password: e.target.value })} />
        </div>
        <div className={styles.actions}>
          {delivery.data.smtp && <Button variant="plain" disabled={action.busy !== null} onClick={remove}>{t("settings.notifications.mailRemove")}</Button>}
          <Button variant="primary" disabled={!input || action.busy !== null} onClick={save}>{t("settings.notifications.save")}</Button>
        </div>
      </li>
    </ListGroup>
  );
}
