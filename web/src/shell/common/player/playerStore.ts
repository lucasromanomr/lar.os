// The page's one audio player. It lives outside every window, so music keeps playing after the
// app that started it closes. Read it with `usePlayer()`; drive it with the functions below.

import { downloadUrl } from "@/api/files";
import { type Track, buildQueue, nextIndex, previousAction, trackFolder, trackTitle } from "./queue";
import { bindMediaSession } from "./mediaSession";

export type PlayerSnapshot = {
  queue: readonly Track[];
  index: number;
  playing: boolean;
  currentTime: number;
  duration: number;
  /** The current track could not be loaded or decoded. */
  failed: boolean;
};

const IDLE: PlayerSnapshot = { queue: [], index: 0, playing: false, currentTime: 0, duration: 0, failed: false };

let snapshot = IDLE;
let audio: HTMLAudioElement | null = null;
const listeners = new Set<() => void>();
let createAudio = (): HTMLAudioElement => new Audio();

/** Lets tests hand in a fake element; the store is reset first. */
export function setAudioFactory(factory: () => HTMLAudioElement): void {
  stopPlayer();
  audio = null;
  createAudio = factory;
}

function update(change: Partial<PlayerSnapshot>): void {
  snapshot = { ...snapshot, ...change };
  for (const listener of listeners) listener();
}

function element(): HTMLAudioElement {
  if (audio) return audio;
  const el = createAudio();
  el.preload = "metadata";
  el.addEventListener("play", () => update({ playing: true }));
  el.addEventListener("pause", () => update({ playing: false }));
  el.addEventListener("timeupdate", () => update({ currentTime: el.currentTime }));
  el.addEventListener("durationchange", () => update({ duration: el.duration }));
  el.addEventListener("ended", next);
  el.addEventListener("error", () => update({ failed: true, playing: false }));
  audio = el;
  return el;
}

function load(index: number): void {
  const track = snapshot.queue[index];
  if (!track) return;
  update({ index, currentTime: 0, duration: 0, failed: false });
  const el = element();
  el.src = downloadUrl(track.path, true);
  // Autoplay rules may refuse; the "pause" state then stays and the user presses play.
  el.play().catch(() => update({ playing: false }));
  bindMediaSession({ title: trackTitle(track), album: trackFolder(track) }, mediaActions);
}

/** Plays `track`, queueing the other audio files of its folder (`siblings`, in shown order). */
export function playAudio(track: Track, siblings: readonly Track[] = []): void {
  const { queue, index } = buildQueue(track, siblings);
  update({ queue });
  load(index);
}

export function togglePlay(): void {
  if (!audio || snapshot.queue.length === 0) return;
  if (audio.paused) audio.play().catch(() => update({ playing: false }));
  else audio.pause();
}

/** Next track; at the end of the queue the player stops on the last one. */
export function next(): void {
  const index = nextIndex(snapshot.index, snapshot.queue.length);
  if (index === null) {
    audio?.pause();
    seek(0);
  } else load(index);
}

export function previous(): void {
  const action = previousAction(snapshot.index, audio?.currentTime ?? 0);
  if (action === "restart") seek(0);
  else load(action);
}

export function seek(seconds: number): void {
  if (!audio) return;
  audio.currentTime = seconds;
  update({ currentTime: seconds });
}

/** Stops and forgets the queue (the close button, and every sign-out). */
export function stopPlayer(): void {
  if (audio) {
    audio.pause();
    audio.removeAttribute("src");
    audio.load();
  }
  bindMediaSession(null, mediaActions);
  update(IDLE);
}

const mediaActions = { play: togglePlay, pause: togglePlay, next, previous, seek };

export function subscribePlayer(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function getPlayer(): PlayerSnapshot {
  return snapshot;
}

/** The track playing (or paused) now, if any. */
export function currentTrack(state: PlayerSnapshot): Track | undefined {
  return state.queue[state.index];
}
