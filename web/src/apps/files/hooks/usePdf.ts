import type { PDFDocumentLoadingTask, PDFDocumentProxy } from "pdfjs-dist";
import { useEffect, useState } from "react";
import { openPdf } from "../lib/pdfDocument";

/** The PDF at `url`, open while the component lives; `failed` when it can't be read. */
export function usePdf(url: string): { doc: PDFDocumentProxy | null; failed: boolean } {
  const [state, setState] = useState<{ url: string; doc: PDFDocumentProxy | null; failed: boolean }>({ url, doc: null, failed: false });
  useEffect(() => {
    let alive = true;
    let task: PDFDocumentLoadingTask | null = null;
    const fail = () => alive && setState({ url, doc: null, failed: true });
    openPdf(url).then((started) => {
      task = started;
      if (!alive) return void started.destroy();
      started.promise.then((doc) => alive && setState({ url, doc, failed: false }), fail);
    }, fail);
    return () => {
      alive = false;
      void task?.destroy();
    };
  }, [url]);
  return state.url === url ? state : { doc: null, failed: false };
}
