import { useMemo } from "react";
import type { FileEntry } from "@/api/files";
import { isPreviewable, isVideo } from "../../lib/fileType";
import { ImagePreview } from "./ImagePreview";
import { VideoPlayer } from "./VideoPlayer";

export type MediaViewerProps = {
  /** The folder's items in the order shown; the viewer steps through the ones of the same kind. */
  entries: readonly FileEntry[];
  /** The photo or video on screen, or null when closed. */
  path: string | null;
  onPath: (path: string | null) => void;
  onDownload: (entry: FileEntry) => void;
};

/** Opens a photo in the image preview or a video in the player, with its siblings. */
export function MediaViewer({ entries, path, onPath, onDownload }: MediaViewerProps) {
  const images = useMemo(() => entries.filter(isPreviewable), [entries]);
  const videos = useMemo(() => entries.filter(isVideo), [entries]);
  if (path === null) return null;
  const close = () => onPath(null);
  const imageIndex = images.findIndex((e) => e.path === path);
  if (imageIndex >= 0) {
    return <ImagePreview images={images} index={imageIndex} onIndex={(i) => onPath(images[i]?.path ?? null)} onClose={close} onDownload={onDownload} />;
  }
  const videoIndex = videos.findIndex((e) => e.path === path);
  if (videoIndex >= 0) {
    return <VideoPlayer videos={videos} index={videoIndex} onIndex={(i) => onPath(videos[i]?.path ?? null)} onClose={close} onDownload={onDownload} />;
  }
  return null;
}
