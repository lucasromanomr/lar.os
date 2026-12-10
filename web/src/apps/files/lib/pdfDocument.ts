import type * as PdfJs from "pdfjs-dist";
import type { PDFDocumentLoadingTask } from "pdfjs-dist";

let library: Promise<typeof PdfJs> | null = null;

/** pdf.js and its worker, loaded the first time a PDF opens (they are about 1 MB). */
function loadLibrary(): Promise<typeof PdfJs> {
  library ??= Promise.all([import("pdfjs-dist"), import("pdfjs-dist/build/pdf.worker.min.mjs?url")]).then(([pdf, worker]) => {
    pdf.GlobalWorkerOptions.workerSrc = worker.default;
    return pdf;
  });
  return library;
}

/**
 * Starts loading a PDF from the server; `destroy()` on the task stops it and frees the worker.
 * pdf.js asks for byte ranges, and `disableAutoFetch` keeps it from pulling the rest of a big
 * file in the background: pages load as they come into view.
 */
export async function openPdf(url: string): Promise<PDFDocumentLoadingTask> {
  const pdf = await loadLibrary();
  return pdf.getDocument({ url, disableAutoFetch: true, rangeChunkSize: 256 * 1024, enableXfa: false });
}
