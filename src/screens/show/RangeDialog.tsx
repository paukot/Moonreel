// SPDX-License-Identifier: GPL-3.0-or-later
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import { rangeOf } from '../../features/show/range';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { Input } from '../../components/ui/Input';

/**
 * Which episodes to play one after another. The range is taken from the list as it is, so an
 * episode that the source does not have is not in it.
 */
export function RangeDialog({
  open,
  onClose,
  episodes,
  first,
  onPlay,
  returnFocus,
}: {
  open: boolean;
  onClose: () => void;
  episodes: EpisodeNumber[];
  /** What the range starts with until another is written. */
  first: EpisodeNumber;
  onPlay: (queue: EpisodeNumber[]) => void;
  returnFocus: () => HTMLElement | null;
}) {
  const { t } = useTranslation(['player', 'show', 'common']);
  const form = useId();
  const [from, setFrom] = useState(first);
  const [to, setTo] = useState(episodes.at(-1) ?? first);
  const range = rangeOf(episodes, from, to);
  const queue = range.episodes;
  // Nothing is said of a field that is empty: it is still being filled in.
  const unknown = (number: string) => (number.trim() ? t('show:jump_none', { number: number.trim() }) : undefined);

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => !next && onClose()}
      title={t('range_play.title')}
      returnFocus={returnFocus}
      actions={
        <>
          <DialogClose render={<Button />}>{t('common:cancel')}</DialogClose>
          <Button variant="primary" type="submit" form={form} disabled={queue.length === 0}>
            {t('range_play.play')}
          </Button>
        </>
      }
    >
      <form
        id={form}
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          if (queue.length === 0) return;
          onClose();
          onPlay(queue);
        }}
      >
        <Input
          live
          label={t('range_play.from')}
          value={from}
          onValueChange={setFrom}
          error={range.fromUnknown ? unknown(from) : undefined}
        />
        <Input
          live
          label={t('range_play.to')}
          value={to}
          onValueChange={setTo}
          error={
            range.toUnknown
              ? unknown(to)
              : range.backwards
                ? t('range_play.backwards', { number: from.trim() })
                : undefined
          }
        />
        <p role="status" className="text-caption text-text-muted">
          {queue.length > 0 && t('show:episode_count', { count: queue.length })}
        </p>
      </form>
    </Dialog>
  );
}
