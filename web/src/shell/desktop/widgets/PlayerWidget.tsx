import { Music, Pause, Play, SkipBack, SkipForward } from "@/design/icons";
import { IconButton, ProgressBar } from "@/design";
import { t } from "@/i18n";
import type { WidgetSize } from "../../handheld/home/widgetModel";
import { currentTrack, next, previous, togglePlay } from "../../common/player/playerStore";
import { formatTime, trackFolder, trackTitle } from "../../common/player/queue";
import { usePlayer } from "../../common/player/usePlayer";
import { Widget } from "./Widget";
import styles from "./Player.module.css";

/** The song playing from Files with play/pause and, with room, skip buttons and the time; says how to start one when idle. */
export function PlayerWidget({ size }: { size: WidgetSize }) {
  const state = usePlayer();
  const track = currentTrack(state);
  const duration = Number.isFinite(state.duration) ? state.duration : 0;
  return (
    <Widget icon={Music} tone="red" title={t("player.nowPlaying")}>
      {track ? (
        <div className={styles.player} data-size={size}>
          <div className={styles.text}>
            <p className={styles.title}>{trackTitle(track)}</p>
            <p className={styles.folder}>{trackFolder(track)}</p>
          </div>
          {size !== "small" && (
            <div className={styles.time}>
              <ProgressBar percent={duration ? (state.currentTime / duration) * 100 : 0} kind="accent" label={t("player.position")} />
              <span>{formatTime(state.currentTime)} / {formatTime(duration)}</span>
            </div>
          )}
          <div className={styles.controls}>
            {size !== "small" && (
              <IconButton label={t("player.previous")} variant="ghost" onClick={previous}>
                <SkipBack />
              </IconButton>
            )}
            <IconButton label={t(state.playing ? "player.pause" : "player.play")} variant="accent" onClick={togglePlay}>
              {state.playing ? <Pause /> : <Play />}
            </IconButton>
            {size !== "small" && (
              <IconButton label={t("player.next")} variant="ghost" onClick={next} disabled={state.index + 1 >= state.queue.length}>
                <SkipForward />
              </IconButton>
            )}
          </div>
        </div>
      ) : (
        <p className={styles.idle}>{t("widgets.player.idle")}</p>
      )}
    </Widget>
  );
}
