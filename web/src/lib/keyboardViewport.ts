const NON_TEXT_INPUTS = new Set(["button", "checkbox", "color", "file", "hidden", "image", "radio", "range", "reset", "submit"]);

/** Whether a text field (or other editable element) has focus, so a virtual keyboard may be up. */
export function isTyping(element: Element | null = document.activeElement): boolean {
  if (!(element instanceof HTMLElement)) return false;
  if (element.isContentEditable || element instanceof HTMLTextAreaElement || element instanceof HTMLSelectElement) return true;
  return element instanceof HTMLInputElement && !NON_TEXT_INPUTS.has(element.type);
}

// Ignore toolbar changes and the suggestion strip on hardware keyboards.
const MIN_KEYBOARD = 100;

/** The layout viewport is temporarily shorter than the desktop. */
export function keyboardResized(doc: Document = document): boolean {
  return doc.documentElement.style.getPropertyValue("--typing-height") !== "";
}

/** A cross-origin app owns its focus. Only its frame is visible to the shell. */
export function frameFocused(doc: Document): boolean {
  return doc.activeElement instanceof HTMLIFrameElement;
}

/** Scroll an internal panel first. Only pan its surface if there is no more scroll room. */
function reveal(win: Window, field: HTMLElement, bottom: number): HTMLElement | undefined {
  const surface = field.closest<HTMLElement>('[role="dialog"], .centered-screen');
  if (!surface) return;
  const limit = bottom - 12;
  const bounds = field.getBoundingClientRect();
  if (bounds.bottom <= limit || bounds.height > limit - (win.visualViewport?.offsetTop ?? 0)) return;
  for (let panel = field.parentElement; panel; panel = panel.parentElement) {
    if (panel.scrollHeight > panel.clientHeight && /^(auto|scroll)$/.test(win.getComputedStyle(panel).overflowY)) {
      panel.scrollTop += field.getBoundingClientRect().bottom - limit;
      if (field.getBoundingClientRect().bottom <= limit) return;
    }
    if (panel === surface) break;
  }
  if (!["absolute", "fixed"].includes(win.getComputedStyle(surface).position)) return;
  const lift = Math.ceil(field.getBoundingClientRect().bottom - limit);
  if (lift <= 0) return;
  surface.style.setProperty("--keyboard-lift", lift + "px");
  surface.dataset.keyboardLift = "";
  return surface;
}

/** Preserve layout in touch browsers that resize both viewports despite the viewport hint. */
export function watchKeyboard(win: Window): () => void {
  const doc = win.document;
  const style = doc.documentElement.style;
  const visual = win.visualViewport;
  // Some WebKit versions expose touch events without reporting a touch count.
  const touch = win.navigator.maxTouchPoints > 0 || "ontouchstart" in win || win.matchMedia("(pointer: coarse)").matches;
  let width = win.innerWidth;
  let height = win.innerHeight;
  let lifted: HTMLElement | undefined;
  let timer: number | undefined;

  function restore() {
    if (!lifted) return;
    lifted.style.removeProperty("--keyboard-lift");
    delete lifted.dataset.keyboardLift;
    lifted = undefined;
  }

  function update() {
    win.clearTimeout(timer);
    const focused = isTyping(doc.activeElement) || frameFocused(doc);
    const zoomed = Math.abs((visual?.scale ?? 1) - 1) >= 0.01;
    const visible = visual?.height ?? win.innerHeight;
    const shrinking = touch && !zoomed && width === win.innerWidth && win.innerHeight < height;
    const hold = shrinking && (focused || keyboardResized(doc));
    // A keyboard animation starts with small changes. Preserve the original
    // height from the first frame, including when focus leaves before dismissal.
    if (hold) {
      style.setProperty("--typing-height", height + "px");
      if (!focused || height - visible < MIN_KEYBOARD) {
        restore();
        // A small change that settles here was probably a browser toolbar.
        timer = win.setTimeout(() => {
          height = win.innerHeight;
          style.removeProperty("--typing-height");
        }, 450);
        return;
      }
    } else {
      width = win.innerWidth;
      height = win.innerHeight;
      style.removeProperty("--typing-height");
    }
    if (!focused || zoomed || frameFocused(doc) || height - visible < MIN_KEYBOARD) {
      restore();
      return;
    }
    // Wait for Safari's own pan. Never scroll the document or inspect an app frame.
    timer = win.setTimeout(() => {
      restore();
      const field = doc.activeElement;
      if (field instanceof HTMLElement && isTyping(field)) {
        lifted = reveal(win, field, (visual?.offsetTop ?? 0) + (visual?.height ?? win.innerHeight));
      }
    }, 100);
  }

  const defer = () => {
    win.clearTimeout(timer);
    timer = win.setTimeout(update, 0);
  };
  doc.addEventListener("focusin", update);
  doc.addEventListener("focusout", defer);
  win.addEventListener("resize", update);
  win.addEventListener("focus", defer);
  visual?.addEventListener("resize", update);
  return () => {
    win.clearTimeout(timer);
    doc.removeEventListener("focusin", update);
    doc.removeEventListener("focusout", defer);
    win.removeEventListener("resize", update);
    win.removeEventListener("focus", defer);
    visual?.removeEventListener("resize", update);
    style.removeProperty("--typing-height");
    restore();
  };
}
