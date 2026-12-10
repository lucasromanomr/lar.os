import * as Popover from "@radix-ui/react-popover";
import { Cpu, Image, MemoryStick, Monitor as MonitorGlyph, Moon, Sparkles, Sun, SunMoon } from "lucide-react";
import { useEffect, useState } from "react";
import { subscribeMetrics } from "../api/client";
import type { SystemMetrics } from "../api/contracts";
import { type MessageKey, locale, t } from "../i18n";
import { formatPercent, usagePercent } from "../lib/format";
import { ACCENTS, type Theme, WALLPAPERS, settings, useSettings } from "../settings/store";

const THEME_OPTIONS: { value: Theme; key: MessageKey; Icon: typeof Sun }[] = [
  { value: "light", key: "settings.theme.light", Icon: Sun },
  { value: "dark", key: "settings.theme.dark", Icon: Moon },
  { value: "auto", key: "settings.theme.auto", Icon: SunMoon },
];

/** Two stacked pills: the Control Center glyph, drawn for Lar. */
function ControlGlyph() {
  return (
    <svg viewBox="0 0 18 18" aria-hidden="true" className="cc-glyph">
      <rect x="1.5" y="3" width="15" height="5" rx="2.5" fill="none" stroke="currentColor" strokeWidth="1.3" />
      <circle cx="13.9" cy="5.5" r="1.6" fill="currentColor" />
      <rect x="1.5" y="10" width="15" height="5" rx="2.5" fill="none" stroke="currentColor" strokeWidth="1.3" />
      <circle cx="4.1" cy="12.5" r="1.6" fill="currentColor" />
    </svg>
  );
}

function LiveStats() {
  const [metrics, setMetrics] = useState<SystemMetrics | null>(null);
  useEffect(() => subscribeMetrics(setMetrics), []);
  const cpu = metrics?.cpu.totalPercent ?? 0;
  const mem = metrics ? usagePercent(metrics.memory.usedBytes, metrics.memory.totalBytes) : 0;
  const row = (Icon: typeof Cpu, label: string, value: number) => (
    <div className="cc-stat">
      <span className="cc-stat-icon">
        <Icon aria-hidden="true" />
      </span>
      <span className="cc-stat-label">{label}</span>
      <span className="cc-stat-bar">
        <span style={{ width: `${value}%` }} />
      </span>
      <span className="cc-stat-value num">{metrics ? formatPercent(value, locale) : "–"}</span>
    </div>
  );
  return (
    <>
      {row(Cpu, t("monitor.cpu"), cpu)}
      {row(MemoryStick, t("monitor.memory"), mem)}
    </>
  );
}

export function ControlCenter({ hostname }: { hostname: string }) {
  const s = useSettings();
  return (
    <Popover.Root>
      <Popover.Trigger className="menubar-item menubar-icon" aria-label={t("cc.title")}>
        <ControlGlyph />
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content className="cc sq-shadow" align="end" sideOffset={5} collisionPadding={8}>
          <div className="cc-grid sq sq-masked-shadow">
            <section className="cc-module cc-appearance sq" aria-label={t("settings.appearance")}>
              <h3 className="cc-heading">{t("settings.appearance")}</h3>
              <div className="cc-theme" role="radiogroup">
                {THEME_OPTIONS.map(({ value, key, Icon }) => (
                  <button
                    key={value}
                    type="button"
                    role="radio"
                    aria-checked={s.theme === value}
                    className="cc-round"
                    onClick={() => settings.update({ theme: value })}
                  >
                    <span className="cc-round-icon">
                      <Icon aria-hidden="true" />
                    </span>
                    <span className="cc-round-label">{t(key)}</span>
                  </button>
                ))}
              </div>
            </section>

            <section className="cc-module cc-server sq" aria-label={hostname || t("app.name")}>
              <h3 className="cc-heading">
                <MonitorGlyph aria-hidden="true" />
                {hostname || t("app.name")}
              </h3>
              <LiveStats />
            </section>

            <section className="cc-module cc-wide sq" aria-label={t("settings.accent")}>
              <h3 className="cc-heading">{t("settings.accent")}</h3>
              <div className="accent-row" role="radiogroup">
                {ACCENTS.map((accent) => (
                  <button
                    key={accent}
                    type="button"
                    role="radio"
                    aria-checked={s.accent === accent}
                    aria-label={t(`settings.accent.${accent}` as MessageKey)}
                    title={t(`settings.accent.${accent}` as MessageKey)}
                    className={`accent-dot accent-${accent}`}
                    onClick={() => settings.update({ accent })}
                  />
                ))}
              </div>
            </section>

            <section className="cc-module cc-wide sq" aria-label={t("settings.wallpaper")}>
              <h3 className="cc-heading">
                <Image aria-hidden="true" />
                {t("settings.wallpaper")}
              </h3>
              <div className="cc-wallpapers" role="radiogroup">
                {WALLPAPERS.map((w) => (
                  <button
                    key={w}
                    type="button"
                    role="radio"
                    aria-checked={s.wallpaper === w}
                    aria-label={t(`settings.wallpaper.${w}` as MessageKey)}
                    className={`wallpaper-thumb sq wallpaper-${w}`}
                    onClick={() => settings.update({ wallpaper: w })}
                  />
                ))}
              </div>
            </section>

            <section className="cc-module cc-wide cc-toggles sq">
              <label className="cc-toggle">
                <Sparkles aria-hidden="true" />
                <span>{t("settings.dockMagnification")}</span>
                <button
                  type="button"
                  role="switch"
                  className="switch"
                  aria-checked={s.dockMagnification}
                  onClick={() => settings.update({ dockMagnification: !s.dockMagnification })}
                />
              </label>
              <label className="cc-toggle">
                <span className="cc-toggle-glyph" aria-hidden="true" />
                <span>{t("settings.reduceTransparency")}</span>
                <button
                  type="button"
                  role="switch"
                  className="switch"
                  aria-checked={s.reduceTransparency}
                  onClick={() => settings.update({ reduceTransparency: !s.reduceTransparency })}
                />
              </label>
            </section>
          </div>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
