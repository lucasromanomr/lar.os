import { ListGroup, Segmented, type Tone, radioGroupItems } from "@/design";
import { t } from "@/i18n";
import { WIDGET_LOOK } from "./WidgetView";
import { type HomeWidget, WIDGET_SIZES, WIDGET_STYLES, WIDGET_TONES, type WidgetPatch, type WidgetSize } from "./widgetModel";
import styles from "./WidgetSettings.module.css";

type Props = {
  widget: HomeWidget;
  onResize: (size: WidgetSize) => void;
  onPatch: (patch: WidgetPatch) => void;
};

/** Size, style (glass, tinted, clear) and colour of a widget. */
export function WidgetLookFields({ widget, onResize, onPatch }: Props) {
  const tone = widget.tone ?? WIDGET_LOOK[widget.kind].tone;
  const toneItem = radioGroupItems<Tone>(WIDGET_TONES, tone, (next) => onPatch({ tone: WIDGET_TONES.find((option) => option === next) }));
  return (
    <>
      <Segmented
        label={t("home.size")}
        options={WIDGET_SIZES.map((size) => ({ value: size, label: t(`home.size.${size}`) }))}
        value={widget.size}
        onChange={onResize}
      />
      <Segmented
        label={t("home.style")}
        options={WIDGET_STYLES.map((style) => ({ value: style, label: t(`home.style.${style}`) }))}
        value={widget.style ?? "glass"}
        onChange={(style) => onPatch({ style })}
      />
      <ListGroup title={t("home.colour")}>
        <div className={styles.swatches} role="radiogroup" aria-label={t("home.colour")}>
          {WIDGET_TONES.map((option) => (
            <button key={option} type="button" {...toneItem(option)} className={styles.swatch} data-tone={option} aria-label={t(`home.tone.${option}`)} title={t(`home.tone.${option}`)} />
          ))}
        </div>
      </ListGroup>
    </>
  );
}
