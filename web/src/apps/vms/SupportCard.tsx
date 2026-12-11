import type { VmSupportDto } from "@/api/generated/VmSupportDto";
import { Card } from "@/design";
import { TriangleAlert } from "@/design/icons";
import { t } from "@/i18n";
import styles from "./VirtualMachines.module.css";
import { installCommand, problemKeys } from "./vmText";

/** Why this server cannot run machines yet, and how to fix each thing, in order. */
export function SupportCard({ support }: { support: VmSupportDto }) {
  const command = installCommand(support.arch, support.problems);
  return (
    <Card className={styles.support}>
      <h3 className={styles.supportTitle}><TriangleAlert aria-hidden="true" />{t("vms.support.title")}</h3>
      <p className={styles.muted}>{t("vms.support.hint")}</p>
      <ul className={styles.problems}>
        {support.problems.map((code) => {
          const keys = problemKeys(code);
          return (
            <li key={code}>
              <strong>{t(keys.title)}</strong>
              <span className={styles.muted}>{t(keys.fix, { arch: support.arch })}</span>
            </li>
          );
        })}
      </ul>
      {command && (
        <>
          <p className={styles.muted}>{t("vms.support.command")}</p>
          <code className={styles.command}>{command}</code>
        </>
      )}
    </Card>
  );
}
