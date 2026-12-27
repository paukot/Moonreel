// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef, useState } from 'react';

/**
 * What is typed and not yet written. It is written when the field is left, on Enter and when
 * the page is left, not at each key press.
 */
export function useDraft<T>(write: (value: T, drop: () => void) => void) {
  const [draft, setDraft] = useState<T>();
  const unwritten = useRef<{ value: T }>(undefined);
  const writeRef = useRef(write);
  useEffect(() => {
    writeRef.current = write;
  });
  /** Shows the stored value again. */
  const drop = () => {
    unwritten.current = undefined;
    setDraft(undefined);
  };
  const commit = () => {
    const typed = unwritten.current;
    unwritten.current = undefined;
    if (typed) writeRef.current(typed.value, drop);
  };
  // Leaving the page does not blur the field first.
  const commitRef = useRef(commit);
  useEffect(() => () => commitRef.current(), []);
  /** Writes what is typed, and shows what is stored from then on. */
  const finish = () => {
    commit();
    drop();
  };
  return {
    draft,
    type: (value: T) => {
      unwritten.current = { value };
      setDraft(value);
    },
    commit,
    drop,
    finish,
    /**
     * For `onBlur`: the field was left. Another window taking the focus blurs it too, and it
     * stays the active element then: what is typed there is not done.
     */
    leave: ({ target }: { target: EventTarget }) => {
      if (document.activeElement !== target) finish();
    },
  };
}
