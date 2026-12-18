import { useState } from "react";
import type { AppSettingsDto } from "@/api/appJobs";
import { Button, Section, SheetFooter, TextField } from "@/design";
import { t } from "@/i18n";
import { generalDraft, generalPatch, iconError, nameError, type GeneralDraft } from "./general";
import { SaveFeedback } from "../SaveFeedback";
import { useSaveSettings } from "./useSaveSettings";
import styles from "./Advanced.module.css";

type Props = { appId: string; settings: AppSettingsDto; onSaved: (settings: AppSettingsDto) => void };

/** The name and icon the app shows on the desktop and in the lists; saving never restarts it. */
export function GeneralSection({ appId, settings, onSaved }: Props) {
  const saved = generalDraft(settings.displayName, settings.iconUrl);
  const [draft, setDraft] = useState<GeneralDraft>(saved);
  const { sending, state, save } = useSaveSettings(appId);
  const patch = generalPatch(saved, draft);
  const changed = Object.keys(patch).length > 0;
  const problems = { displayName: nameError(draft.displayName), iconUrl: iconError(draft.iconUrl) };
  const valid = !problems.displayName && !problems.iconUrl;
  const submit = () =>
    void save(patch).then((next) => {
      if (!next) return;
      setDraft(generalDraft(next.displayName, next.iconUrl));
      onSaved(next);
    });

  return (
    <Section inset={false} title={t("installed.advanced.general")}>
      <div className={styles.pair}>
        <TextField
          disabled={sending}
          label={t("installed.advanced.name")}
          placeholder={t("installed.advanced.namePlaceholder")}
          value={draft.displayName}
          maxLength={64}
          error={problems.displayName ? t(problems.displayName) : undefined}
          onChange={(e) => setDraft({ ...draft, displayName: e.currentTarget.value })}
        />
        <TextField
          disabled={sending}
          label={t("installed.advanced.icon")}
          placeholder="https://"
          value={draft.iconUrl}
          spellCheck={false}
          inputMode="url"
          error={problems.iconUrl ? t(problems.iconUrl) : undefined}
          onChange={(e) => setDraft({ ...draft, iconUrl: e.currentTarget.value })}
        />
      </div>
      <span className={styles.hint}>{t("installed.advanced.generalHint")}</span>
      <SheetFooter cancel={t("common.close")} start={<SaveFeedback state={state} changed={changed} />}>
        <Button variant="primary" disabled={!changed || !valid || sending} onClick={submit}>
          {t("installed.settings.save")}
        </Button>
      </SheetFooter>
    </Section>
  );
}
