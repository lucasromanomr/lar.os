// @vitest-environment happy-dom
import { describe, expect, it, vi } from "vitest";
import type { DragEvent } from "react";
import { dropTargetProps } from "./dropTarget";

const event = (altKey = false) => {
  const el = document.createElement("li");
  return { altKey, ctrlKey: false, preventDefault: vi.fn(), stopPropagation: vi.fn(), currentTarget: el, dataTransfer: { dropEffect: "none" } } as unknown as DragEvent<HTMLElement> & { currentTarget: HTMLElement };
};

describe("dropTargetProps", () => {
  it("highlights and drops when the target accepts, copying with Option", () => {
    const onDrop = vi.fn();
    const props = dropTargetProps({ accepts: () => true, onDrop });
    const over = event(true);
    props.onDragOver?.(over);
    expect(over.preventDefault).toHaveBeenCalled();
    expect(over.dataTransfer.dropEffect).toBe("copy");
    expect(over.currentTarget.dataset.dropOver).toBe("");
    const drop = event();
    props.onDrop?.(drop);
    expect(onDrop).toHaveBeenCalledWith(false);
  });

  it("ignores drags it does not accept", () => {
    const onDrop = vi.fn();
    const props = dropTargetProps({ accepts: () => false, onDrop });
    const over = event();
    props.onDragOver?.(over);
    props.onDrop?.(over);
    expect(over.preventDefault).not.toHaveBeenCalled();
    expect(onDrop).not.toHaveBeenCalled();
    expect(dropTargetProps(undefined)).toEqual({});
  });
});
