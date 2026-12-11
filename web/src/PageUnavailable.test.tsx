// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { t } from "./i18n";
import { PageUnavailable } from "./PageUnavailable";

it("can retry when a page is unavailable", () => {
  const retry = vi.fn();
  render(<PageUnavailable onRetry={retry} />);

  expect(screen.getByText(t("app.unreachable"))).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
  expect(retry).toHaveBeenCalledOnce();
});
