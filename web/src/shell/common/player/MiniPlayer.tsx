import { Pause, Play, SkipForward } from "@/design/icons";
import { t } from "@/i18n";
import { currentTrack, next, togglePlay } from "./playerStore";
import { trackTitle } from "./queue";
import { usePlayer } from "./usePlayer";
import styles from "./Player.module.css";

/** Compact controls for the Dock: play/pause, the title and next. Hidden when idle. */
export function MiniPlayer() {
  const state = usePlayer();
  const track = currentTrack(state);
  if (!track) return null;
  const progress = state.duration > 0 ? state.currentTime / state.duration : 0;
  return (
    <div className={styles.mini} role="group" aria-label={t("player.nowPlaying")}>
      <button
        type="button"
        className={styles.miniButton}
        aria-label={t(state.playing ? "player.pause" : "player.play")}
        title={t(state.playing ? "player.pause" : "player.play")}
        onClick={togglePlay}
      >
        {state.playing ? <Pause aria-hidden="true" /> : <Play aria-hidden="true" />}
      </button>
      <span className={styles.miniTitle} title={track.name}>
        {trackTitle(track)}
        <span className={styles.miniBar} style={{ scale: `${progress} 1` }} aria-hidden="true" />
      </span>
      <button
        type="button"
        className={styles.miniButton}
        aria-label={t("player.next")}
        title={t("player.next")}
        onClick={next}
        disabled={state.index + 1 >= state.queue.length}
      >
        <SkipForward aria-hidden="true" />
      </button>
    </div>
  );
}
