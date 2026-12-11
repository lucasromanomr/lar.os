import { useEffect, useRef, useState, type KeyboardEvent, type RefObject } from "react";
import { locale, t } from "@/i18n";
import type { FilesPrefs } from "../lib/filesPrefs";
import { nextRate, playerAction } from "../lib/playerKeys";
import type { StageControls } from "./useStageControls";

/** How long a shortcut's feedback stays over the video. */
const OSD_MS = 900;

type Options = {
  prefs: FilesPrefs;
  stage: RefObject<StageControls | null>;
  /** Moves to the video `delta` places away, when there is one. */
  step: (delta: -1 | 1) => void;
};

/**
 * Keyboard shortcuts of the video player (see `playerKeys.ts`), the current speed and the
 * short text flashed over the video after each one. Keys typed in the seek bar or pressed on
 * a button (Space, Enter) keep their own meaning.
 */
export function usePlayerKeys({ prefs, stage, step }: Options) {
  const [rate, setRate] = useState(prefs.playbackRate);
  const [osd, setOsd] = useState<{ text: string; id: number } | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);

  const flash = (text: string | null) => {
    if (!text) return;
    setOsd((old) => ({ text, id: (old?.id ?? 0) + 1 }));
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setOsd(null), OSD_MS);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const target = event.target;
    if (target instanceof HTMLInputElement) return;
    if (target instanceof HTMLButtonElement && (event.key === " " || event.key === "Enter")) return;
    const action = playerAction(event, prefs);
    if (!action) return;
    event.preventDefault();
    if (action.kind === "video") return step(action.delta);
    if (action.kind === "rate") {
      const next = nextRate(rate, action.delta);
      setRate(next);
      return flash(t("files.video.osd.rate", { n: next.toLocaleString(locale) }));
    }
    flash(stage.current?.act(action) ?? null);
  };

  return { onKeyDown, rate, osd };
}
