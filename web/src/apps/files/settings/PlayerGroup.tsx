import { FastForward, Film, Gauge, Keyboard, Volume2 } from "@/design/icons";
import { AppIcon, ListGroup, ListRow, Segmented, Select, Toggle } from "@/design";
import { locale, t } from "@/i18n";
import { setFilesPrefs, useFilesPrefs } from "../hooks/useFilesPrefs";
import { PLAYBACK_RATES, SEEK_STEPS } from "../lib/filesPrefs";

/**
 * Settings > Files: how the video player behaves (arrow keys, skip length, speed, volume,
 * next video), with the full list of shortcuts in the footer.
 */
export function PlayerGroup() {
  const prefs = useFilesPrefs();
  const label = t("files.prefs.arrowKeys");
  return (
    <ListGroup anchor="files.prefs.player" title={t("files.prefs.player")} footer={t("files.prefs.shortcuts")}>
      <ListRow leading={<AppIcon icon={Keyboard} tone="graphite" size={30} />} title={label}
        trailing={<Segmented label={label} value={prefs.arrowKeys} onChange={(arrowKeys) => setFilesPrefs({ arrowKeys })}
          options={[{ value: "videos", label: t("files.prefs.arrowKeys.videos") }, { value: "seek", label: t("files.prefs.arrowKeys.seek") }]} />} />
      <ListRow leading={<AppIcon icon={FastForward} tone="blue" size={30} />} title={t("files.prefs.seekStep")}
        trailing={<Select label={t("files.prefs.seekStep")} hideLabel value={String(prefs.seekStep)} onChange={(value) => setFilesPrefs({ seekStep: Number(value) })}
          options={SEEK_STEPS.map((n) => ({ value: String(n), label: t("files.prefs.seconds", { n }) }))} />} />
      <ListRow leading={<AppIcon icon={Gauge} tone="orange" size={30} />} title={t("files.prefs.playbackRate")}
        trailing={<Select label={t("files.prefs.playbackRate")} hideLabel value={String(prefs.playbackRate)} onChange={(value) => setFilesPrefs({ playbackRate: Number(value) })}
          options={PLAYBACK_RATES.map((n) => ({ value: String(n), label: t("files.prefs.rate", { n: n.toLocaleString(locale) }) }))} />} />
      <ListRow leading={<AppIcon icon={Volume2} tone="green" size={30} />} title={t("files.prefs.rememberVolume")}
        trailing={<Toggle label={t("files.prefs.rememberVolume")} checked={prefs.rememberVolume} onChange={(rememberVolume) => setFilesPrefs({ rememberVolume })} />} />
      <ListRow leading={<AppIcon icon={Film} tone="pink" size={30} />} title={t("files.prefs.autoplayNext")}
        trailing={<Toggle label={t("files.prefs.autoplayNext")} checked={prefs.autoplayNext} onChange={(autoplayNext) => setFilesPrefs({ autoplayNext })} />} />
    </ListGroup>
  );
}
