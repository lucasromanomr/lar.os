import { t } from "../../i18n";
import { StoreIcon } from "../../shell/icons";
import { Toolbar } from "../../shell/Toolbar";

/** Placeholder until the app store arrives (stage 3, track 3d). */
export function Store() {
  return (
    <div className="store">
      <Toolbar title={t("apps.store")} />
      <div className="empty store-empty">
        <span className="store-icon">
          <StoreIcon />
        </span>
        <strong>{t("store.soonTitle")}</strong>
        <p>{t("store.soonBody")}</p>
      </div>
    </div>
  );
}
