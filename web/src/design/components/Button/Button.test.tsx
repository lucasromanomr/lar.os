// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Button, LinkButton } from "./Button";

describe("Button", () => {
  it("is a non-submitting button by default and calls onClick", () => {
    const onClick = vi.fn();
    render(<Button onClick={onClick}>Save</Button>);
    const button = screen.getByRole("button", { name: "Save" });
    expect(button.getAttribute("type")).toBe("button");
    fireEvent.click(button);
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("does not fire when disabled", () => {
    const onClick = vi.fn();
    render(<Button disabled onClick={onClick}>Save</Button>);
    fireEvent.click(screen.getByRole("button"));
    expect(onClick).not.toHaveBeenCalled();
  });
});

it("retains link semantics and forwards navigation attributes", () => {
  render(<LinkButton variant="primary" target="_blank" rel="noopener" href="/docs">Read docs</LinkButton>);
  const link = screen.getByRole("link", { name: "Read docs" });
  expect(link.getAttribute("href")).toBe("/docs");
  expect(link.getAttribute("rel")).toBe("noopener");
});
