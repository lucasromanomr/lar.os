# Video conversion (playing any video in the browser)

## Goal
Every video in Files plays in the browser, even formats browsers do not support (AVI, WMV,
MPEG-2, HEVC in Chrome, MKV in Safari...). The server converts them while they play, on the
GPU when the machine has one.

## Behaviour
- The player first tries the file itself (HTTP ranges, native seeking, no server work).
- When the browser reports an error, or plays sound with no picture, the player asks
  `GET /api/v1/media/video?path=` for the length and the encoder, then plays
  `GET /api/v1/media/video/stream?path=&start=` instead: H.264 + AAC stereo in fragmented MP4,
  produced live by `ffmpeg`.
- A live stream has no length and cannot be seeked, so the player shows its own seek bar
  under the video; seeking asks for a new stream at that second and the browser closing the
  old request stops the old conversion.
- When the conversion fails too, the player offers the download.
- The player says what decodes and what encodes the video, for example "decodes on GPU
  (Raspberry Pi), encodes on processor".
- Settings > Files shows the same two answers from `GET /api/v1/media/acceleration`.

## Decoders
Reading the source is picked apart from writing H.264, because some machines decode in
hardware but cannot encode (a Raspberry Pi 5 decodes HEVC only). Picked once, in this order:

| Decoder | `-hwaccel` | Needs | Typical machine |
|---|---|---|---|
| CUDA | `cuda` | `/dev/nvidia0` | NVIDIA cards |
| VA-API | `vaapi` | `/dev/dri/renderD128` | Intel and AMD GPUs |
| DRM | `drm` | a Video4Linux device named `rpi-hevc-dec` | Raspberry Pi 5 with Raspberry Pi's ffmpeg |
| Software | none | nothing | everything else |

- A decoder counts only when `ffmpeg -hwaccels` lists it and its device exists, and a test run
  (ten frames of a small H.264 sample through the whole pipeline, as `nobody`) succeeds.
- No `-hwaccel_output_format` is set, so decoded frames come back to memory and the existing
  filters work, and ffmpeg falls back to the CPU on its own for codecs the hardware cannot
  read (the Pi only reads HEVC; everything else is decoded by the CPU).
- VA-API decoding and encoding share one device (`-init_hw_device vaapi=va:...`).
- The process gets one extra group: the encoder's device group wins; a decoder needing another
  group fails its test and the CPU decodes.

## Encoders
Picked once, on the first video, in this order:

| Encoder | ffmpeg name | Needs | Typical machine |
|---|---|---|---|
| NVENC | `h264_nvenc` | `/dev/nvidia0` | NVIDIA cards |
| VA-API | `h264_vaapi` | `/dev/dri/renderD128` | Intel and AMD GPUs |
| V4L2 M2M | `h264_v4l2m2m` | `/dev/video11` | Raspberry Pi 4 |
| Software | `libx264` | nothing | everything else, including the Raspberry Pi 5 (no H.264 encoder) |

- An encoder counts only when `ffmpeg -encoders` lists it **and** its device exists (Debian's
  ffmpeg lists all of them everywhere), and it must pass a short test encode; otherwise the
  CPU is used and a warning is logged.
- Output is capped at 720p on the CPU (a Pi 5 keeps up with `veryfast`) and 1080p on hardware.
- One conversion at a time on the CPU, two on hardware. A new stream waits up to 5 seconds
  for a slot, then answers `rate_limited`.

## Security
- Only files whose extension is a video are accepted, and paths stay inside the files root.
- The file is opened by the server and given to `ffmpeg`/`ffprobe` as standard input
  (`-i fd:`), so decoding runs as `nobody`. With hardware, the process also gets the device's
  group (unless the device is open to everyone), which is all it needs to reach the GPU.
- Arguments are passed one by one; nothing goes through a shell.
- `start` is whole seconds, at most two days.

## Edge cases
- A file with no audio track converts fine (`-map 0:a:0?`).
- `ffprobe` without a duration (some live captures) leaves the seek bar disabled; playback
  still works from the start.
- ffmpeg older than 6 cannot read a seekable `fd:` input; conversion then fails and the player
  offers the download.
