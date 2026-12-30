// SPDX-License-Identifier: GPL-3.0-or-later
import { useQueryClient } from '@tanstack/react-query';
import { useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import { canTransition, transition } from '../../app/viewTransition';
import { catalogQuery, showPath } from './show';

/** How long a press waits for what is known of the show, so that its page has the picture to grow into. */
const WAITS_MS = 150;

/** The picture of the card that was pressed. One among several of the same show cannot be told. */
function pressedArt(id: AnilistId): HTMLElement | undefined {
  const arts = [...document.querySelectorAll<HTMLElement>(`[data-show="${id}"] [data-card-art]`)];
  const on = (state: string) => arts.find((art) => art.closest('[data-show]')?.matches(state));
  return on(':hover') ?? on(':focus') ?? (arts.length === 1 ? arts[0] : undefined);
}

/** Goes to the page of a show from its card, whose picture grows into that of the page. */
export function useOpenShow(): (id: AnilistId) => void {
  const client = useQueryClient();
  const navigate = useNavigate();
  return (id) => {
    const path = showPath({ anilist: id });
    const art = canTransition() ? pressedArt(id) : undefined;
    if (!art) {
      void navigate(path);
      return;
    }
    // A failure is told by the page.
    const known = client.query(catalogQuery({ anilist: id })).catch(() => undefined);
    const waited = new Promise((resolve) => setTimeout(resolve, WAITS_MS));
    void Promise.race([known, waited]).then(() => {
      art.style.viewTransitionName = 'show-art';
      transition('show', async () => {
        art.style.viewTransitionName = '';
        // The new page is drawn when this is over, which the transition takes its picture of.
        await navigate(path, { flushSync: true });
      });
    });
  };
}
