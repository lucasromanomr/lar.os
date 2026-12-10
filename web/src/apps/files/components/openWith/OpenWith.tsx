import { useState } from "react";
import type { FileEntry } from "@/api/files";
import { playAudio } from "@/shell/common/player";
import type { Viewer } from "../../lib/openWith";
import { ImagePreview } from "../media/ImagePreview";
import { VideoPlayer } from "../media/VideoPlayer";
import { OpenWithSheet, type OpenWithActions } from "./OpenWithSheet";
import { PdfViewer } from "../pdf/PdfViewer";
import { TextPreview } from "./TextPreview";

export type OpenWithProps = Omit<OpenWithActions, "onView"> & {
  entry: FileEntry;
  /** Skip the sheet and open this viewer at once (text files open as text). */
  initial?: Viewer;
  onClose: () => void;
};

/** The "Open With" sheet and, once one is picked, the viewer for that file alone. */
export function OpenWith({ entry, initial, onClose, onDownload, onShare, onInfo }: OpenWithProps) {
  const [viewer, setViewer] = useState<Viewer | null>(initial ?? null);
  const only = [entry];
  const noop = () => undefined;
  switch (viewer) {
    case "image":
      return <ImagePreview images={only} index={0} onIndex={noop} onClose={onClose} onDownload={onDownload} />;
    case "video":
      return <VideoPlayer videos={only} index={0} onIndex={noop} onClose={onClose} onDownload={onDownload} />;
    case "pdf":
      return <PdfViewer entry={entry} onClose={onClose} onDownload={onDownload} />;
    case "text":
      return <TextPreview entry={entry} onClose={onClose} onDownload={onDownload} />;
    default:
      break;
  }
  const view = (picked: Viewer) => {
    if (picked !== "audio") return setViewer(picked);
    playAudio(entry, []);
    onClose();
  };
  return <OpenWithSheet entry={entry} onClose={onClose} onView={view} onDownload={onDownload} onShare={onShare} onInfo={onInfo} />;
}
