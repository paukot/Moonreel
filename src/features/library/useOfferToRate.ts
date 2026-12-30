// SPDX-License-Identifier: GPL-3.0-or-later
// Offers to rate a show whose last episode was watched. Never a dialog by itself: whoever wants
// to rate it presses the button.
import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocation } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import { onHostEvent } from '../../api/events';
import { showToast } from '../../components/ui/toasts';
import { useNaming } from '../show/named';
import { editEntry } from './listStore';
import { entryQuery } from './queries';

export function useOfferToRate(): void {
  const client = useQueryClient();
  const { t } = useTranslation('notices');
  const naming = useNaming();
  // The watch page asks for a score itself, once the video is over.
  const watching = useLocation().pathname === '/watch';
  const offer = useRef<(id: AnilistId) => Promise<void>>(undefined);
  useEffect(() => {
    offer.current = async (id) => {
      if (watching) return;
      const { show, entry } = await client.query({ ...entryQuery(id), staleTime: 0 });
      if (!entry || entry.score !== null) return;
      showToast({
        level: 'success',
        message: t('rate.finished', { title: naming(show.info, show.title) }),
        action: { label: t('rate.action'), onClick: () => editEntry(id) },
      });
    };
  });
  useEffect(() => {
    const listening = onHostEvent('moonreel://library/changed', ({ anilist_id: id, finished }) => {
      if (id && finished) offer.current?.(id).catch(() => undefined);
    });
    // Not heard, nothing is offered. That the lists are not followed, the session's mirror says.
    listening.catch(() => undefined);
    return () => {
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, []);
}
