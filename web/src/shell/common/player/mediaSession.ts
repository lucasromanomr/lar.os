// Shows the track on the lock screen, the notification shade and hardware media keys through
// the Media Session API, where the browser has it.

export type MediaInfo = { title: string; album: string };
export type MediaActions = {
  play: () => void;
  pause: () => void;
  next: () => void;
  previous: () => void;
  seek: (seconds: number) => void;
};

/** Sets the shown track and the key handlers; `null` clears both. */
export function bindMediaSession(info: MediaInfo | null, actions: MediaActions): void {
  const session = globalThis.navigator?.mediaSession;
  if (!session || typeof MediaMetadata === "undefined") return;
  session.metadata = info ? new MediaMetadata({ title: info.title, album: info.album, artist: "LarOS" }) : null;
  const handlers: [MediaSessionAction, MediaSessionActionHandler | null][] = [
    ["play", info ? actions.play : null],
    ["pause", info ? actions.pause : null],
    ["nexttrack", info ? actions.next : null],
    ["previoustrack", info ? actions.previous : null],
    ["seekto", info ? (details) => details.seekTime !== undefined && actions.seek(details.seekTime) : null],
  ];
  for (const [action, handler] of handlers) {
    try {
      session.setActionHandler(action, handler);
    } catch {
      // This browser does not know the action; skip it.
    }
  }
}
