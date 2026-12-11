import { t } from "@/i18n";
import shared from "../Settings.module.css";
import styles from "./Api.module.css";
import { McpGroup } from "./McpGroup";
import { RequestsGroup } from "./RequestsGroup";
import { TokensGroup } from "./TokensGroup";

/** Agents & API: personal tokens that let agents, scripts and integrations use LarOS as you. */
export function ApiPage() {
  return (
    <div className={shared.page}>
      <p className={styles.intro}>{t("settings.api.intro")}</p>
      <RequestsGroup />
      <TokensGroup />
      <McpGroup />
    </div>
  );
}
