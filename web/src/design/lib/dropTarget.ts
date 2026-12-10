import type { DragEvent } from "react";

/** Something items can be dropped on: a folder, a sidebar place, the Trash. */
export type DropTarget = {
  /** Whether what is being dragged right now may land here. */
  accepts: () => boolean;
  /** `copy` is true when Option/Alt (or Ctrl) was held, as in Finder. */
  onDrop: (copy: boolean) => void;
};

const wantsCopy = (event: DragEvent) => event.altKey || event.ctrlKey;

/**
 * Drag handlers for a drop target. While something acceptable hovers it, the element gets
 * `data-drop-over` so CSS can highlight it, and the cursor shows copy or move.
 */
export function dropTargetProps(target: DropTarget | undefined) {
  if (!target) return {};
  return {
    onDragOver: (event: DragEvent<HTMLElement>) => {
      if (!target.accepts()) return;
      event.preventDefault();
      event.stopPropagation();
      event.dataTransfer.dropEffect = wantsCopy(event) ? "copy" : "move";
      event.currentTarget.dataset.dropOver = "";
    },
    onDragLeave: (event: DragEvent<HTMLElement>) => {
      delete event.currentTarget.dataset.dropOver;
    },
    onDrop: (event: DragEvent<HTMLElement>) => {
      delete event.currentTarget.dataset.dropOver;
      if (!target.accepts()) return;
      event.preventDefault();
      event.stopPropagation();
      target.onDrop(wantsCopy(event));
    },
  };
}
