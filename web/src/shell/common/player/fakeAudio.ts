// Test helper: a stand-in for <audio> that never touches the network. It records the source and
// fires the events a browser would.

export class FakeAudio extends EventTarget {
  src = "";
  preload = "";
  paused = true;
  currentTime = 0;
  duration = Number.NaN;

  play(): Promise<void> {
    this.paused = false;
    this.dispatchEvent(new Event("play"));
    return Promise.resolve();
  }

  pause(): void {
    this.paused = true;
    this.dispatchEvent(new Event("pause"));
  }

  load(): void {}

  removeAttribute(name: string): void {
    if (name === "src") this.src = "";
  }
}
