import { Receipt } from "@/design/icons";
import { useCallback, useState } from "react";
import { powerApi } from "@/api/power";
import { AppIcon, Button, ListGroup, ListRow, TextField } from "@/design";
import { locale, t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { parseCurrency, parseTariff } from "./energyLogic";
import styles from "./Energy.module.css";

/** Price of a kWh and its currency, saved together; `onSaved` lets the chart re-price. */
export function TariffGroup({ onSaved }: { onSaved: () => void }) {
  const load = useCallback(() => powerApi.energySettings(), []);
  const settings = useResource(load);
  const action = useAction();
  // Drafts are `null` until edited, so the fields follow the saved values.
  const [tariffDraft, setTariff] = useState<string | null>(null);
  const [currencyDraft, setCurrency] = useState<string | null>(null);
  const tariff = tariffDraft ?? (settings.data ? new Intl.NumberFormat(locale, { maximumFractionDigits: 4, useGrouping: false }).format(settings.data.tariffPerKwh) : "");
  const currency = currencyDraft ?? settings.data?.currency ?? "";

  // Untouched, the saved value counts as is: the field shows it rounded to four decimals.
  const price = tariffDraft === null ? (settings.data?.tariffPerKwh ?? null) : parseTariff(tariffDraft);
  const code = parseCurrency(currency);
  const dirty = settings.data !== null && (price !== settings.data.tariffPerKwh || code !== settings.data.currency);

  const save = () => {
    const current = settings.data;
    if (!current || price === null || code === null) return;
    void action.run("tariff", async () => {
      settings.set(await powerApi.saveEnergySettings({ ...current, tariffPerKwh: price, currency: code }));
      setTariff(null);
      setCurrency(null);
      onSaved();
    });
  };

  return (
    <ListGroup anchor="settings.energy.tariff" title={t("settings.energy.tariff")} footer={<span className={action.error ? styles.error : undefined}>{action.error ?? t("settings.energy.tariff.hint")}</span>}>
      <ListRow leading={<AppIcon icon={Receipt} tone="green" size={30} />} title={t("settings.energy.tariff.price")}
        trailing={<TextField label={t("settings.energy.tariff.price")} hideLabel className={styles.numberField} inputMode="decimal" value={tariff}
          error={tariff && price === null ? t("settings.energy.tariff.priceError") : undefined} onChange={(e) => setTariff(e.target.value)} />} />
      <ListRow title={t("settings.energy.tariff.currency")} subtitle={t("settings.energy.tariff.currencyHint")}
        trailing={<TextField label={t("settings.energy.tariff.currency")} hideLabel className={styles.codeField} maxLength={3} value={currency}
          autoCapitalize="characters" error={currency && code === null ? t("settings.energy.tariff.currencyError") : undefined}
          onChange={(e) => setCurrency(e.target.value)} />} />
      <li className={styles.saveRow}>
        <Button variant="primary" size="sm" disabled={!dirty || price === null || code === null || action.busy !== null} onClick={save}>{t("settings.save")}</Button>
      </li>
    </ListGroup>
  );
}
