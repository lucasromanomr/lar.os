// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ListGroup } from "./ListGroup";
import { ListRow } from "./ListRow";

describe("ListGroup and ListRow", () => {
  it("renders static rows as text and clickable rows as buttons", () => {
    const onClick = vi.fn();
    render(
      <ListGroup title="Hardware">
        <ListRow title="Memory" trailing="8 GB" />
        <ListRow title="Network" subtitle="Wi-Fi" onClick={onClick} />
      </ListGroup>,
    );
    expect(screen.getByRole("heading", { name: "Hardware" })).toBeTruthy();
    expect(screen.getAllByRole("listitem")).toHaveLength(2);
    expect(screen.queryByRole("button", { name: /Memory/ })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /Network/ }));
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("keeps a trailing control separate from the row action", () => {
    const onRow = vi.fn();
    const onTrailing = vi.fn();
    render(
      <ListGroup>
        <ListRow title="Share" onClick={onRow} trailing={<button type="button" onClick={onTrailing}>Copy</button>} />
      </ListGroup>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    expect(onTrailing).toHaveBeenCalledOnce();
    expect(onRow).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: /Share/ }).contains(screen.getByRole("button", { name: "Copy" }))).toBe(false);
  });
});
