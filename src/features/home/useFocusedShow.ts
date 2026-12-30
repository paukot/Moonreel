// SPDX-License-Identifier: GPL-3.0-or-later
// The card a controller rests on, which the billboard shows: there is no pointer to rest on it for a
// preview (docs/02, Controller mode).
import { useEffect, useState, type RefObject } from 'react';
import type { AnilistId } from '../../api/bindings/AnilistId';
import { uncovered } from '../../components/uncovered';
import { useInputModeStore } from '../../nav/inputMode';

/** So that a row that is gone along does not change it with every card. */
const RESTS_MS = 300;

/** Whether at least half of the billboard is seen. Else a change would be for nobody. */
function isSeen(billboard: HTMLElement): boolean {
  const main = billboard.closest('main');
  if (!main) return false;
  const { top, bottom } = billboard.getBoundingClientRect();
  return bottom - uncovered(main).top >= (bottom - top) / 2;
}

export function useFocusedShow(billboard: RefObject<HTMLElement | null>) {
  const [show, setShow] = useState<AnilistId>();
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    const onFocus = ({ target }: FocusEvent) => {
      clearTimeout(timer);
      const top = billboard.current;
      if (useInputModeStore.getState().mode !== 'controller' || !top || !(target instanceof Element)) return;
      const id = target.closest<HTMLElement>('main [data-show]')?.dataset.show;
      if (id === undefined) return;
      timer = setTimeout(() => isSeen(top) && setShow(Number(id)), RESTS_MS);
    };
    document.addEventListener('focusin', onFocus);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('focusin', onFocus);
    };
  }, [billboard]);
  return [show, () => setShow(undefined)] as const;
}
