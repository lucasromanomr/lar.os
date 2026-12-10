// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { useReorder } from "./useReorder";

/** Three 100 px wide items in a row; happy-dom has no layout, so their boxes are stubbed. */
function Row({ onMove, onClick }: { onMove: (from: number, to: number) => void; onClick?: (dragged: boolean) => void }) {
  const { dragging, begin, dragged } = useReorder(onMove);
  return (
    <div>
      {["a", "b", "c"].map((name, index) => (
        <button
          key={name}
          type="button"
          ref={(el) => {
            if (el) el.getBoundingClientRect = () => DOMRect.fromRect({ x: index * 100, y: 0, width: 100, height: 100 });
          }}
          data-dragging={dragging === index}
          onPointerDown={begin(index)}
          onClick={() => onClick?.(dragged())}
        >
          {name}
        </button>
      ))}
    </div>
  );
}

const pointer = (type: string, x: number, init: PointerEventInit = {}) =>
  act(() => void window.dispatchEvent(new PointerEvent(type, { pointerId: 1, clientX: x, clientY: 50, ...init })));

function press(name: string, x: number) {
  fireEvent.pointerDown(screen.getByText(name), { button: 0, isPrimary: true, pointerId: 1, clientX: x, clientY: 50 });
}

describe("useReorder", () => {
  it("moves the held item to the slot it is dropped on", () => {
    const onMove = vi.fn();
    render(<Row onMove={onMove} />);
    press("a", 50);
    pointer("pointermove", 260);
    expect(screen.getByText("a").dataset.dragging).toBe("true");
    expect(screen.getByText("a").style.translate).toBe("210px 0px");
    expect(screen.getByText("b").style.translate).toBe("-100px 0px");
    pointer("pointerup", 260);
    expect(onMove).toHaveBeenCalledWith(0, 2);
    expect(screen.getByText("a").dataset.dragging).toBe("false");
    expect(screen.getByText("b").style.translate).toBe("");
  });

  it("treats a small wobble as a tap, not a drag", () => {
    const onMove = vi.fn();
    const onClick = vi.fn();
    render(<Row onMove={onMove} onClick={onClick} />);
    press("b", 150);
    pointer("pointermove", 154);
    pointer("pointerup", 154);
    fireEvent.click(screen.getByText("b"));
    expect(onMove).not.toHaveBeenCalled();
    expect(onClick).toHaveBeenCalledWith(false);
  });

  it("tells the click that ends a drag that it was one", () => {
    const onClick = vi.fn();
    render(<Row onMove={vi.fn()} onClick={onClick} />);
    press("c", 250);
    pointer("pointermove", 50);
    pointer("pointerup", 50);
    fireEvent.click(screen.getByText("c"));
    expect(onClick).toHaveBeenCalledWith(true);
  });

  it("commits nothing when the gesture is cancelled or another pointer moves", () => {
    const onMove = vi.fn();
    render(<Row onMove={onMove} />);
    press("a", 50);
    pointer("pointermove", 260, { pointerId: 2 });
    expect(screen.getByText("a").dataset.dragging).toBe("false");
    pointer("pointermove", 260);
    pointer("pointercancel", 260);
    expect(onMove).not.toHaveBeenCalled();
    expect(screen.getByText("a").style.translate).toBe("");
  });

  it("ignores secondary buttons", () => {
    const onMove = vi.fn();
    render(<Row onMove={onMove} />);
    fireEvent.pointerDown(screen.getByText("a"), { button: 2, isPrimary: true, pointerId: 1, clientX: 50, clientY: 50 });
    pointer("pointermove", 260);
    pointer("pointerup", 260);
    expect(onMove).not.toHaveBeenCalled();
  });
});
