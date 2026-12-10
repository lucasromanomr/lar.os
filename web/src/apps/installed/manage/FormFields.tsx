import { Segmented, TextArea, TextField } from "@/design";
import { t } from "@/i18n";
import type { FormDraft } from "./customSource";
import styles from "./Manage.module.css";

type Props = { form: FormDraft; onChange: (form: FormDraft) => void };

const RESTARTS = ["no", "always", "unless-stopped", "on-failure"] as const;
const LISTS = [
  { key: "ports", placeholder: "8080:80\n53:53/udp" },
  { key: "volumes", placeholder: "/DATA/AppData/web:/config\n/DATA/Media:/media:ro" },
  { key: "env", placeholder: "TZ=America/Sao_Paulo" },
] as const;

/** One container described field by field; lists take one entry per line. */
export function FormFields({ form, onChange }: Props) {
  const set = <K extends keyof FormDraft>(key: K, value: FormDraft[K]) => onChange({ ...form, [key]: value });
  const restartOptions = RESTARTS.map((value) => ({ value, label: t(`installed.restartPolicy.${value}`) }));
  return (
    <>
      <div className={styles.pair}>
        <TextField label={t("installed.custom.image")} value={form.image} spellCheck={false} placeholder="nginx:alpine" onChange={(e) => set("image", e.currentTarget.value)} />
        <TextField label={t("installed.custom.memory")} inputMode="numeric" value={form.memoryMib} placeholder="512" onChange={(e) => set("memoryMib", e.currentTarget.value)} />
      </div>
      <div className={styles.lists}>
        {LISTS.map(({ key, placeholder }) => (
          <TextArea
            key={key}
            label={t(`installed.custom.list.${key}`)}
            code
            rows={5}
            wrap="off"
            value={form[key]}
            spellCheck={false}
            placeholder={placeholder}
            onChange={(e) => set(key, e.currentTarget.value)}
          />
        ))}
      </div>
      <span className={styles.label}>{t("installed.custom.restart")}</span>
      <div className={styles.scroll}>
        <Segmented
          label={t("installed.custom.restart")}
          options={restartOptions}
          value={form.restart === "" ? "no" : form.restart}
          onChange={(value) => set("restart", value)}
        />
      </div>
    </>
  );
}
