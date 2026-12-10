import type { PDFDocumentProxy, RenderTask } from "pdfjs-dist";
import { useEffect, useRef, useState, type RefObject } from "react";
import { t } from "@/i18n";
import { canvasRatio, pageScale } from "../../lib/pdfLayout";
import styles from "./Pdf.module.css";

export type PdfPageProps = {
  doc: PDFDocumentProxy;
  number: number;
  /** Width the page should fill at zoom 1, in CSS pixels. */
  width: number;
  zoom: number;
  /** Size of page 1 in points: the placeholder until this page is measured. */
  first: { width: number; height: number };
  scroller: RefObject<HTMLElement | null>;
};

/** One page: a placeholder of the right size, drawn on a canvas only while it is near the view. */
export function PdfPage({ doc, number, width, zoom, first, scroller }: PdfPageProps) {
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [near, setNear] = useState(false);
  const [points, setPoints] = useState(first);
  useEffect(() => {
    const element = box.current;
    if (!element) return;
    const observer = new IntersectionObserver(
      ([entry]) => entry && setNear(entry.isIntersecting),
      { root: scroller.current, rootMargin: "100% 0px" },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, [scroller]);
  useEffect(() => {
    const target = canvas.current;
    if (!near || !target) return;
    let task: RenderTask | null = null;
    let alive = true;
    void doc.getPage(number).then((page) => {
      if (!alive) return;
      const base = page.getViewport({ scale: 1 });
      setPoints({ width: base.width, height: base.height });
      const scale = pageScale(base.width, width, zoom);
      const ratio = canvasRatio(base.width * scale, base.height * scale, window.devicePixelRatio);
      const viewport = page.getViewport({ scale: scale * ratio });
      target.width = Math.floor(viewport.width);
      target.height = Math.floor(viewport.height);
      task = page.render({ canvas: target, viewport });
      task.promise.then(() => target.setAttribute("data-drawn", ""), () => undefined);
    });
    return () => {
      alive = false;
      task?.cancel();
      target.removeAttribute("data-drawn");
    };
  }, [doc, near, number, width, zoom]);
  const scale = pageScale(points.width, width, zoom);
  return (
    <div ref={box} className={styles.page} style={{ width: points.width * scale, height: points.height * scale }}>
      <canvas ref={canvas} className={styles.canvas} role="img" aria-label={t("files.pdf.page", { n: number })} />
    </div>
  );
}
