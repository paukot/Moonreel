// SPDX-License-Identifier: GPL-3.0-or-later
// "Mark episodes 3–7 as watched too?", under the list of a show page (docs/02, Show page).
import { useLayoutEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import type { CatalogEpisode } from '../../api/bindings/CatalogEpisode';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import { cameByKey } from '../../components/intoView';
import { Button } from '../../components/ui/Button';
import { uncovered } from '../../components/uncovered';
import { unwatchedBelow } from '../../features/show/marks';
import { useShowStore } from '../../features/show/store';

export function EarlierEpisodes({
  show,
  episodes,
  saved,
  progress,
  onMark,
}: {
  show: string;
  episodes: readonly EpisodeNumber[];
  saved: readonly CatalogEpisode[];
  progress: number;
  onMark: (episodes: EpisodeNumber[], watched: boolean) => void;
}) {
  const { t } = useTranslation('show');
  const declined = useShowStore((state) => state.declined[show]);
  const missing = unwatchedBelow(episodes, saved, progress);
  const offered = missing.filter((episode) => !declined?.has(episode));
  if (offered.length === 0) return null;

  const [from, to] = [offered[0]!, offered[offered.length - 1]!];
  const whole = missing.indexOf(to) - missing.indexOf(from) + 1 === offered.length;
  return (
    <Question
      text={
        offered.length === 1
          ? t('offer.one', { number: from })
          : whole
            ? t('offer.many', { from, to })
            : t('offer.count', { count: offered.length })
      }
      onAccept={() => onMark(offered, true)}
      onDismiss={() => useShowStore.getState().decline(show, offered)}
    />
  );
}

const RING = 4;

function Question({ text, onAccept, onDismiss }: { text: string; onAccept: () => void; onDismiss: () => void }) {
  const { t } = useTranslation('show');
  const box = useRef<HTMLDivElement>(null);
  const row = useRef<Element>(null);

  useLayoutEffect(() => {
    const question = box.current!;
    const list = question.parentElement!;
    let frame = 0;
    const note = (focused: Element | null) => {
      const item = focused?.closest('[role="listitem"]');
      if (!item || !list.contains(item)) return;
      row.current = item;
      if (!cameByKey(focused!)) return;
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        const main = question.closest('main')!;
        const { top, bottom } = item.getBoundingClientRect();
        const under = bottom + RING - question.getBoundingClientRect().top;
        if (under > 0 && top < main.getBoundingClientRect().bottom) main.scrollTop += under;
      });
    };
    const taken = (event: Event) => note(event.target as Element);
    list.addEventListener('focusin', taken);
    note(document.activeElement);
    return () => {
      list.removeEventListener('focusin', taken);
      cancelAnimationFrame(frame);
    };
  }, []);

  const answer = (change: () => void) => {
    const question = box.current!;
    const view = uncovered(question.closest('main')!);
    const end = question.getBoundingClientRect().top;
    const inView = (item: Element) => {
      const { top, bottom } = item.getBoundingClientRect();
      return top >= view.top && bottom <= end;
    };
    const rows = [...question.parentElement!.querySelectorAll('[role="listitem"]')];
    const was = row.current;
    const next = was && rows.includes(was) && inView(was) ? was : (rows.filter(inView).at(-1) ?? rows.at(-1));
    next?.querySelector<HTMLElement>('button')?.focus({ preventScroll: true });
    change();
  };

  return (
    <div
      ref={box}
      role="status"
      className="sticky bottom-4 flex flex-wrap items-center gap-2 rounded-lg bg-surface-4 p-3 shadow-raised light:border light:border-border"
    >
      <p className="me-auto">{text}</p>
      <Button onClick={() => answer(onAccept)}>{t('offer.accept')}</Button>
      <Button variant="ghost" onClick={() => answer(onDismiss)}>
        {t('offer.dismiss')}
      </Button>
    </div>
  );
}
