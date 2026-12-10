import { useId } from "react";
import { Segmented, TextField } from "@/design";
import { t } from "@/i18n";
import { FormFields } from "./FormFields";
import { SOURCE_KINDS, type SourceDraft, type SourceKind } from "./customSource";
import styles from "./Manage.module.css";

type Props = {
  kind: SourceKind;
  onKind: (kind: SourceKind) => void;
  draft: SourceDraft;
  onDraft: (draft: SourceDraft) => void;
};

const COMPOSE_EXAMPLE = 'services:\n  web:\n    image: nginx:alpine\n    ports:\n      - "8080:80"';
const RUN_EXAMPLE = "docker run -d --name web -p 8080:80 \\\n  -v /DATA/web:/usr/share/nginx/html:ro nginx:alpine";

/** First step of "Add custom app": what the user already has for the app. */
export function SourceStep({ kind, onKind, draft, onDraft }: Props) {
  const textId = useId();
  const options = SOURCE_KINDS.map((value) => ({ value, label: t(`installed.custom.kind.${value}`) }));
  const text = kind === "compose" ? draft.compose : draft.command;
  return (
    <div className={styles.form}>
      <div className={styles.scroll}>
        <Segmented label={t("installed.custom.kindLabel")} options={options} value={kind} onChange={onKind} />
      </div>
      {kind === "url" && (
        <TextField
          label={t("installed.custom.url")}
          value={draft.url}
          inputMode="url"
          spellCheck={false}
          placeholder="https://raw.githubusercontent.com/…/compose.yaml"
          onChange={(e) => onDraft({ ...draft, url: e.currentTarget.value })}
        />
      )}
      {(kind === "compose" || kind === "dockerRun") && (
        <>
          <label htmlFor={textId} className={styles.label}>
            {t(kind === "compose" ? "installed.custom.compose" : "installed.custom.command")}
          </label>
          <textarea
            id={textId}
            className={styles.compose}
            value={text}
            spellCheck={false}
            placeholder={kind === "compose" ? COMPOSE_EXAMPLE : RUN_EXAMPLE}
            onChange={(e) =>
              onDraft(kind === "compose" ? { ...draft, compose: e.currentTarget.value } : { ...draft, command: e.currentTarget.value })
            }
          />
        </>
      )}
      {kind === "form" && <FormFields form={draft.form} onChange={(form) => onDraft({ ...draft, form })} />}
      <p className={styles.hint}>{t(`installed.custom.kindHint.${kind}`)}</p>
    </div>
  );
}
