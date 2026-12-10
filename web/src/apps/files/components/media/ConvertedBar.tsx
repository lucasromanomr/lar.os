import type { VideoInfo } from "@/api/media";
import { t } from "@/i18n";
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

/** Seek bar under a converted video, with what is converting it (GPU or CPU). */
export function ConvertedBar({ info, time, onSeek }: ConvertedBarProps) {
  const duration = info?.durationSeconds ?? 0;
  const engine = info?.hardware ? t("files.video.gpu", { encoder: info.encoder.toUpperCase() }) : t("files.video.cpu");
  return (
    <div className={styles.bar}>
      <p className={styles.note}>{info ? t("files.video.converting", { engine }) : t("files.video.preparing")}</p>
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
