// Words for what converts a video on the server (GPU or processor), shown under a converted
// video and in Settings > Files.
import type { AccelerationDto } from "@/api/generated/AccelerationDto";
import { t } from "@/i18n";

/** Brand-like names for the ffmpeg hardware back ends. */
const NAMES: Record<string, string> = {
  cuda: "NVIDIA",
  nvenc: "NVIDIA",
  vaapi: "VA-API",
  drm: "Raspberry Pi",
  v4l2m2m: "V4L2",
};

/** "GPU (VA-API)" for a hardware back end, else "processor". */
export function engineLabel(name: string, hardware: boolean): string {
  return hardware ? t("files.video.gpu", { encoder: NAMES[name] ?? name.toUpperCase() }) : t("files.video.cpu");
}

/** What decodes and what encodes, as labels. */
export function accelerationLabels(acc: AccelerationDto): { decode: string; encode: string } {
  return {
    decode: engineLabel(acc.decoder, acc.hardwareDecode),
    encode: engineLabel(acc.encoder, acc.hardwareEncode),
  };
}
