// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef, useState } from 'react';

/**
 * What is typed and not yet written. It is written when the field is left, on Enter and when
 * the page is left, not at each key press.
 */
export function useDraft<T>(write: (value: T) => void) {
  const [draft, setDraft] = useState<T>();
  const unwritten = useRef<{ value: T }>(undefined);
  const writeRef = useRef(write);
  useEffect(() => {
    writeRef.current = write;
  });
  const commit = () => {
    const typed = unwritten.current;
    unwritten.current = undefined;
    if (typed) writeRef.current(typed.value);
  };
  // Leaving the page does not blur the field first.
  const commitRef = useRef(commit);
  useEffect(() => () => commitRef.current(), []);
  return {
    draft,
    type: (value: T) => {
      unwritten.current = { value };
      setDraft(value);
    },
    commit,
    /** Shows the stored value again. */
    drop: () => {
      unwritten.current = undefined;
      setDraft(undefined);
    },
  };
}
