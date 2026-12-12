import { useId, useState } from "react";
import type { AppSettingsDto } from "@/api/appJobs";
import { Badge, Button, Card, Section, SheetFooter, TextField } from "@/design";
import { t } from "@/i18n";
import { useSaveSettings } from "./advanced/useSaveSettings";
import { editTags, validTag } from "./imageTags";
import { SaveFeedback } from "./SaveFeedback";
import styles from "./ImageTagsSection.module.css";

type Props = {
  appId: string;
  settings: AppSettingsDto;
  busy: boolean;
  onSaved: (next: AppSettingsDto) => void;
  onRuntime: () => void;
};

/** Shows each service's Compose tag separately from the optional tag selected by the owner. */
export function ImageTagsSection({ appId, settings, busy, onSaved, onRuntime }: Props) {
  const [edits, setEdits] = useState(() => new Map<string, string>());
  const { values, imageTags, changed, valid } = editTags(settings, edits);
  const { state, sending, save } = useSaveSettings(appId);
  const pinned = settings.imagePolicy === "pinned";

  const submit = async () => {
    const next = await save({ imageTags });
    if (next) {
      setEdits(new Map());
      onSaved(next);
    }
  };

  return (
    <Section inset={false} title={t("installed.advanced.imageTags")}>
      <p className={styles.hint}>{t("installed.tags.hint")}</p>
      {pinned && (
        <Card className={styles.policy} role="note">
          <p>{t("installed.tags.pinned")}</p>
          <Button size="sm" onClick={onRuntime}>{t("installed.settings.runtime")}</Button>
        </Card>
      )}
      {settings.fileServices.length === 0 && <p>{t("installed.tags.empty")}</p>}
      {settings.fileServices.map(({ service, imageTag }) => (
        <TagField
          key={service}
          service={service}
          base={imageTag}
          value={values.get(service) ?? ""}
          disabled={pinned || sending || busy}
          onChange={(value) => setEdits(new Map(edits).set(service, value))}
        />
      ))}
      <SheetFooter
        cancel={t("common.close")}
        start={
          <>
            {changed && valid && !pinned && <span>{t("installed.tags.restart")}</span>}
            <SaveFeedback state={state} changed={changed} />
          </>
        }
      >
        <Button variant="primary" disabled={!changed || !valid || pinned || sending || busy} onClick={() => void submit()}>
          {t("installed.settings.save")}
        </Button>
      </SheetFooter>
    </Section>
  );
}

type FieldProps = { service: string; base: string | null; value: string; disabled: boolean; onChange: (value: string) => void };

function TagField({ service, base, value, disabled, onChange }: FieldProps) {
  const hint = useId();
  return (
    <Card as="section" className={styles.entry}>
      <div className={styles.description}>
        <div className={styles.name}>
          <h4>{service}</h4>
          {base && <Badge tone={value ? "accent" : "neutral"}>{t(value ? "installed.defaults.custom" : "installed.defaults.compose")}</Badge>}
        </div>
        <p id={hint} className={styles.hint}>{base ? t("installed.tags.default", { tag: base }) : t("installed.tags.unsupported")}</p>
      </div>
      {base && (
        <div className={styles.controls}>
          <TextField
            label={t("installed.tags.label", { service })} hideLabel
            name={`imageTag-${service}`}
            aria-describedby={hint}
            autoComplete="off" autoCapitalize="off" autoCorrect="off" spellCheck={false}
            placeholder={base} disabled={disabled} value={value}
            error={validTag(value) ? undefined : t("installed.tags.invalid")}
            onChange={(e) => onChange(e.currentTarget.value)}
          />
          <Button size="sm" variant="plain" aria-label={t("installed.tags.restore", { service })} disabled={disabled || !value} onClick={() => onChange("")}>
            {t("installed.tags.reset")}
          </Button>
        </div>
      )}
    </Card>
  );
}
