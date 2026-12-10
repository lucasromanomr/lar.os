# Audio player

Music from the files root keeps playing while the user moves around LarOS: closing the Files window, opening other apps or switching to the home screen does not stop it. The player belongs to the shell, not to any app.

## Behaviour

- Opening an audio file in Files (double click, tap, or Enter) starts it in the player. Audio means the extensions Files already classifies as audio: mp3, flac, wav, ogg, m4a, aac, opus. Whether the browser can decode a given file is only known when it tries; a file it cannot play shows "This file can't be played." in the player instead of an error dialog.
- The queue is the folder the file was opened from: its audio files in the order Files shows them, starting at the picked one. Opening another file replaces the queue.
- When a track ends, the next one starts. After the last track the player stops at its start and keeps the card visible, so the user can play the album again.
- "Previous" restarts the current track when more than three seconds have played, or on the first track; otherwise it goes back one track.
- The close button stops playback and forgets the queue. Signing out (or a session that expires) does the same, so the next account never hears the previous one's music.
- The sound is streamed from `GET /api/v1/files/download?path=…&inline=1` with range requests, so seeking works and a large file is never loaded whole.

## Where it shows

- **Desktop**: a compact group at the end of the Dock (play/pause, title with a thin progress line, next) and the full card at the top of Control Center (title, folder, position slider, elapsed and remaining time, previous, play/pause, next, close).
- **iPhone and iPad**: the full card under the server card on the home screen.
- **Lock screen and media keys**: through the browser's Media Session API, where it exists, with the title, the folder as the album, and play, pause, next, previous and seek actions.
- Nothing is shown while the player is idle.

## Limits

- One player per browser tab. Two tabs play independently.
- No cover art, artist or tag reading yet: the title is the file name without its extension and the "album" is the folder name. Reading tags would need a server endpoint.
- No shuffle, repeat or volume control: the device's own volume is used.
- Mobile browsers may refuse to start sound without a tap; the player then stays paused until the user presses play.

## Code

`web/src/shell/common/player/`: `queue.ts` (pure rules, tested), `playerStore.ts` (the single `<audio>` element and its state, read with `usePlayer()`), `mediaSession.ts`, `NowPlaying.tsx` (card) and `MiniPlayer.tsx` (Dock). Apps start playback with `playAudio(track, siblings)` from `@/shell/common/player`.
