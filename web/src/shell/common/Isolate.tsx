import { Component, type ReactNode } from "react";

type Props = {
  name: string;
  children: ReactNode;
  /** Shown instead of the part when it fails; nothing by default. */
  fallback?: ReactNode;
  /** Told about the error, after it is logged. */
  onError?: (error: unknown) => void;
};

/**
 * Keeps one part of the shell (Dock, widgets, icons, an app window...) from taking the whole
 * screen down: if it throws while rendering, only that part is replaced (by `fallback`, or
 * nothing) and the error goes to the console.
 */
export class Isolate extends Component<Props, { failed: boolean }> {
  override state = { failed: false };

  static getDerivedStateFromError(): { failed: boolean } {
    return { failed: true };
  }

  override componentDidCatch(error: unknown): void {
    console.error(`[shell] ${this.props.name} failed to render`, error);
    this.props.onError?.(error);
  }

  override render(): ReactNode {
    return this.state.failed ? (this.props.fallback ?? null) : this.props.children;
  }
}
