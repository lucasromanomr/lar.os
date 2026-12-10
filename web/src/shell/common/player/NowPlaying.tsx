import { Music, Pause, Play, SkipBack, SkipForward, X } from "@/design/icons";
import { IconButton, cx } from "@/design";
import { t } from "@/i18n";
import { currentTrack, next, previous, seek, stopPlayer, togglePlay } from "./playerStore";
import { formatTime, trackFolder, trackTitle } from "./queue";
import { usePlayer } from "./usePlayer";
import styles from "./Player.module.css";

/** Full player card (Control Center, home screen): title, scrubber and controls. Hidden when idle. */
export function NowPlaying({ className }: { className?: string }) {
  const state = usePlayer();
  const track = currentTrack(state);
  if (!track) return null;
  const duration = Number.isFinite(state.duration) ? state.duration : 0;
  return (
    <section className={cx(styles.card, "sq", className)} aria-label={t("player.nowPlaying")}>
      <div className={styles.header}>
        <span className={cx(styles.art, "sq")} aria-hidden="true">
          <Music />
        </span>
        <div className={styles.text}>
          <p className={styles.title}>{trackTitle(track)}</p>
          <p className={styles.subtitle}>
            {state.failed
              ? t("player.failed")
              : trackFolder(track) || t("player.queue", { index: state.index + 1, count: state.queue.length })}
          </p>
        </div>
        <IconButton label={t("player.close")} size="sm" variant="ghost" onClick={stopPlayer}>
          <X />
        </IconButton>
      </div>
      <input
        type="range"
        className={styles.scrubber}
        aria-label={t("player.position")}
        aria-valuetext={`${formatTime(state.currentTime)} / ${formatTime(duration)}`}
        min={0}
        max={duration || 1}
        step={1}
        value={Math.min(state.currentTime, duration)}
        disabled={!duration}
        onChange={(event) => seek(Number(event.currentTarget.value))}
      />
      <div className={styles.times} aria-hidden="true">
        <span>{formatTime(state.currentTime)}</span>
        <span>-{formatTime(Math.max(0, duration - state.currentTime))}</span>
      </div>
      <div className={styles.controls}>
        <IconButton label={t("player.previous")} variant="ghost" onClick={previous}>
          <SkipBack />
        </IconButton>
        <IconButton label={t(state.playing ? "player.pause" : "player.play")} size="lg" variant="accent" onClick={togglePlay}>
          {state.playing ? <Pause /> : <Play />}
        </IconButton>
        <IconButton label={t("player.next")} variant="ghost" onClick={next} disabled={state.index + 1 >= state.queue.length}>
          <SkipForward />
        </IconButton>
      </div>
    </section>
  );
}
