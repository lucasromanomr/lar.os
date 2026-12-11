import { useEffect, useRef, useState, type Ref } from "react";
import { Button } from "@/design";
import { downloadUrl } from "@/api/files";
import { mediaApi, videoStreamUrl, type VideoInfo } from "@/api/media";
import { t } from "@/i18n";
import { useStageControls, type StageControls } from "../../hooks/useStageControls";
import { readVolume, saveVolume } from "../../lib/playerVolume";
import { afterError, hasNoPicture, seekStart, type PlaybackMode } from "../../lib/videoPlayback";
import { ConvertedBar } from "./ConvertedBar";
import styles from "./Viewer.module.css";
import converted from "./Converted.module.css";

export type VideoStageProps = {
  /** The video to play; give the component `key={path}` so a new video starts over. */
  path: string;
  onEnded: () => void;
  onDownload: () => void;
  /** Speed to play at; follows the player's speed keys. */
  rate: number;
  /** Start at the stored volume and store changes (Settings > Files). */
  rememberVolume: boolean;
  /** What the player's keyboard shortcuts drive. */
  ref?: Ref<StageControls>;
};

/**
 * Plays the file itself first (HTTP ranges, native seeking). When the browser cannot play it,
 * switches to the server's converted stream (GPU when there is one) with its own seek bar,
 * since a live stream restarts at each seek. When that fails too, offers the download.
 */
export function VideoStage({ path, onEnded, onDownload, rate, rememberVolume, ref }: VideoStageProps) {
  const [mode, setMode] = useState<PlaybackMode>("direct");
  const [info, setInfo] = useState<VideoInfo | null>(null);
  const [start, setStart] = useState(0);
  const [time, setTime] = useState(0);
  const video = useRef<HTMLVideoElement>(null);
  const isConverted = mode === "converted";
  const seek = (target: number) => {
    const next = seekStart(target, info?.durationSeconds ?? null);
    setStart(next);
    setTime(next);
  };
  useStageControls(ref, video, isConverted ? seek : null, time);
  useEffect(() => {
    if (video.current) video.current.playbackRate = rate;
  }, [rate]);

  const fail = () => {
    const next = afterError(mode);
    setMode(next);
    if (next === "converted") mediaApi.videoInfo(path).then(setInfo, () => setMode("failed"));
  };

  if (mode === "failed") {
    return (
      <div className={styles.unplayable} role="alert">
        <p>{t("files.video.unplayable")}</p>
        <Button onClick={onDownload}>{t("files.download")}</Button>
      </div>
    );
  }
  const ready = (v: HTMLVideoElement) => {
    v.playbackRate = rate;
    if (!rememberVolume) return;
    const stored = readVolume();
    v.volume = stored.volume;
    v.muted = stored.muted;
  };
  const player = (
    // oxlint-disable-next-line jsx-a11y/media-has-caption -- personal videos have no caption files
    <video
      key={isConverted ? `converted-${start}` : "direct"}
      className={styles.video}
      src={isConverted ? videoStreamUrl(path, start) : downloadUrl(path, true)}
      controls
      autoPlay
      playsInline
      ref={video}
      onLoadedMetadata={(event) => {
        ready(event.currentTarget);
        if (!isConverted && hasNoPicture(event.currentTarget)) fail();
      }}
      onVolumeChange={(event) => rememberVolume && saveVolume({ volume: event.currentTarget.volume, muted: event.currentTarget.muted })}
      onTimeUpdate={(event) => isConverted && setTime(start + event.currentTarget.currentTime)}
      onError={fail}
      onEnded={onEnded}
    />
  );
  if (!isConverted) return player;
  return (
    <div className={converted.column}>
      {player}
      <ConvertedBar info={info} time={time} onSeek={seek} />
    </div>
  );
}
