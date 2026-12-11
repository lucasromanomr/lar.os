import type { VideoInfo } from "@/api/media";
import { t } from "@/i18n";
import { accelerationLabels } from "../../lib/acceleration";
import { formatClock } from "../../lib/videoPlayback";
import styles from "./Converted.module.css";

export type ConvertedBarProps = {
  /** `null` while the server is still answering. */
  info: VideoInfo | null;
  /** Position in the whole video, in seconds. */
  time: number;
  /** Restarts the conversion at this second. */
  onSeek: (seconds: number) => void;
};

/** Seek bar under a converted video, with what decodes and encodes it (GPU or processor). */
export function ConvertedBar({ info, time, onSeek }: ConvertedBarProps) {
  const duration = info?.durationSeconds ?? 0;
  const engines = info && accelerationLabels(info.acceleration);
  return (
    <div className={styles.bar}>
      <p className={styles.note}>{engines ? t("files.video.converting", engines) : t("files.video.preparing")}</p>
      <div className={styles.seek}>
        <span>{formatClock(time)}</span>
        <input
          type="range"
          className={styles.range}
          aria-label={t("files.video.seek")}
          aria-valuetext={`${formatClock(time)} / ${formatClock(duration)}`}
          min={0}
          max={duration || 1}
          step={1}
          value={Math.min(time, duration)}
          disabled={!duration}
          onChange={(event) => onSeek(Number(event.currentTarget.value))}
        />
        <span>{formatClock(duration)}</span>
      </div>
    </div>
  );
}
