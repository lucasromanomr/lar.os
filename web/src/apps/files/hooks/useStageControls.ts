import { useImperativeHandle, type Ref, type RefObject } from "react";
import { t } from "@/i18n";
import { clampVolume, type PlayerAction } from "../lib/playerKeys";

/** What the video player can ask of its stage; `act` answers the text to flash over the video. */
export type StageControls = { act: (action: PlayerAction) => string | null };

/**
 * Gives the player `act` for the playing `<video>`. A converted stream cannot seek natively,
 * so seeking calls `seekConverted` (a new stream at that second) instead.
 */
export function useStageControls(
  ref: Ref<StageControls> | undefined,
  video: RefObject<HTMLVideoElement | null>,
  seekConverted: ((target: number) => void) | null,
  time: number,
) {
  useImperativeHandle(ref, () => ({
    act(action) {
      const v = video.current;
      if (!v) return null;
      switch (action.kind) {
        case "seek": {
          if (seekConverted) seekConverted(time + action.seconds);
          else v.currentTime = Math.min(Math.max(v.currentTime + action.seconds, 0), Number.isFinite(v.duration) ? v.duration : Infinity);
          const n = Math.abs(action.seconds);
          return t(action.seconds > 0 ? "files.video.osd.forward" : "files.video.osd.back", { n });
        }
        case "play": {
          const willPlay = v.paused;
          if (willPlay) v.play().catch(() => undefined);
          else v.pause();
          return t(willPlay ? "files.video.osd.play" : "files.video.osd.pause");
        }
        case "volume":
          v.muted = false;
          v.volume = clampVolume(v.volume + action.delta);
          return t("files.video.osd.volume", { n: Math.round(v.volume * 100) });
        case "mute":
          v.muted = !v.muted;
          return t(v.muted ? "files.video.osd.muted" : "files.video.osd.unmuted");
        case "fullscreen":
          if (document.fullscreenElement) document.exitFullscreen().catch(() => undefined);
          else v.requestFullscreen?.().catch(() => undefined);
          return null;
        default:
          return null;
      }
    },
  }), [video, seekConverted, time]);
}
