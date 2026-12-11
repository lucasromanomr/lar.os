import { useEffect, useEffectEvent, useRef, useState } from "react";
import type { EditorLanguage } from "../lib/editorLanguage";
import type { EditorEvents, MountedEditor } from "../components/editor/codemirror";

/**
 * Mounts the lazily loaded CodeMirror editor in `host` once `text` is known; a new `text`
 * (after a reload) replaces the content. Events are effect events, so new handlers never
 * remount the editor.
 */
export function useCodeMirror(text: string | null, language: EditorLanguage | null, events: EditorEvents) {
  const host = useRef<HTMLDivElement>(null);
  const [editor, setEditor] = useState<MountedEditor | null>(null);
  const onChange = useEffectEvent((next: string) => events.onChange(next));
  const onSave = useEffectEvent(() => events.onSave());
  const initialText = useEffectEvent(() => text ?? "");
  const ready = text !== null;

  useEffect(() => {
    if (!ready || !host.current) return;
    let mounted: MountedEditor | null = null;
    let live = true;
    const parent = host.current;
    void import("../components/editor/codemirror").then(({ mountEditor }) => {
      if (!live) return;
      mounted = mountEditor(parent, initialText(), language, { onChange, onSave });
      mounted.focus();
      setEditor(mounted);
    });
    return () => {
      live = false;
      mounted?.destroy();
      setEditor(null);
    };
  }, [ready, language]); // later texts go through setText below

  useEffect(() => {
    if (editor && text !== null && editor.text() !== text) editor.setText(text);
  }, [editor, text]);

  return { host, editor };
}
