import { Component, type ReactNode } from "react";

type Props = { name: string; children: ReactNode };

/**
 * Keeps one part of the shell (Dock, widgets, icons...) from taking the whole screen down:
 * if it throws while rendering, only that part disappears and the error goes to the console.
 */
export class Isolate extends Component<Props, { failed: boolean }> {
  override state = { failed: false };

  static getDerivedStateFromError(): { failed: boolean } {
    return { failed: true };
  }

  override componentDidCatch(error: unknown): void {
    console.error(`[shell] ${this.props.name} failed to render`, error);
  }

  override render(): ReactNode {
    return this.state.failed ? null : this.props.children;
  }
}
