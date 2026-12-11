import { Zap } from "@/design/icons";
import { powerApi } from "@/api/power";
import { Sparkline } from "@/design";
import { locale, t } from "@/i18n";
import type { WidgetSize } from "../../../handheld/home/widgetModel";
import { Widget } from "../Widget";
import { usePolled } from "./usePolled";
import styles from "./Server.module.css";

const watts = new Intl.NumberFormat(locale, { maximumFractionDigits: 1 });

/** What the server draws now, measured or estimated, with the last few minutes as a chart when there is room. */
export function PowerWidget({ size }: { size: WidgetSize }) {
  const { samples } = usePolled("power", powerApi.now, 5000, 60);
  const now = samples.at(-1);
  return (
    <Widget icon={Zap} tone="yellow" title={t("widgets.power")}>
      {size !== "small" && samples.length > 1 && (
        <Sparkline className={styles.chart} series={[{ values: samples.map((s) => s.watts), color: "var(--swatch-orange)" }]} label={t("widgets.power")} height={size === "large" ? 160 : 56} />
      )}
      <div className={`${styles.stack} ${styles.bottom}`}>
        <p className={styles.big}>
          {now ? watts.format(now.watts) : "—"}
          <small>W</small>
        </p>
        {now && <p className={styles.footnote}>{t(now.source === "estimate" ? "widgets.power.estimated" : "widgets.power.measured")}</p>}
      </div>
    </Widget>
  );
}
