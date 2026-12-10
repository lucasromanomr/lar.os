import type { PDFDocumentProxy } from "pdfjs-dist";
import { useEffect, useRef, useState } from "react";
import { currentPage } from "../../lib/pdfLayout";
import { PdfPage } from "./PdfPage";
import styles from "./Pdf.module.css";

export type PdfPagesProps = { doc: PDFDocumentProxy; zoom: number; onPage: (page: number) => void };

/** Every page of the document in one scrolling column that follows the viewer's width. */
export function PdfPages({ doc, zoom, onPage }: PdfPagesProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const [first, setFirst] = useState<{ width: number; height: number } | null>(null);
  useEffect(() => {
    const element = scroller.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => entry && setWidth(entry.contentRect.width));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    let alive = true;
    void doc.getPage(1).then((page) => {
      const base = page.getViewport({ scale: 1 });
      if (alive) setFirst({ width: base.width, height: base.height });
    });
    return () => {
      alive = false;
    };
  }, [doc]);
  const onScroll = () => {
    const element = scroller.current;
    if (!element) return;
    const tops = Array.from(element.children, (child) => (child as HTMLElement).offsetTop - element.offsetTop);
    const atEnd = element.scrollTop + element.clientHeight >= element.scrollHeight - 2;
    onPage(currentPage(tops, element.scrollTop + element.clientHeight / 2, atEnd));
  };
  const pages = Array.from({ length: doc.numPages }, (_, i) => i + 1);
  return (
    <div ref={scroller} className={styles.scroller} onScroll={onScroll} data-allow-zoom>
      {first && width > 0 && pages.map((n) => (
        <PdfPage key={n} doc={doc} number={n} width={width} zoom={zoom} first={first} scroller={scroller} />
      ))}
    </div>
  );
}
