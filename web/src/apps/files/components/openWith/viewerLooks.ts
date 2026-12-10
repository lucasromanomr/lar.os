import { FileText, Film, Image, Music, PdfFile, type IconComponent } from "@/design/icons";
import type { Viewer } from "../../lib/openWith";

/** Icon of each in-app viewer on the "Open With" sheet. */
export const VIEWER_LOOKS: Record<Viewer, IconComponent> = { image: Image, video: Film, audio: Music, text: FileText, pdf: PdfFile };
