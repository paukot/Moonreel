// SPDX-License-Identifier: GPL-3.0-or-later
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from './Button';
import { IconButton } from './IconButton';

/** As many places whatever the page is, so that the arrows stay under the pointer. */
const PLACES = 7;
const GAP = '…';

const from = (first: number, length: number) => Array.from({ length }, (_, at) => first + at);

/** The numbers that are shown. Null stands for those that are left out. */
function places(page: number, pages: number): (number | null)[] {
  if (pages <= PLACES) return from(1, pages);
  const atOnce = PLACES - 2;
  if (page < atOnce) return [...from(1, atOnce), null, pages];
  if (page > pages - atOnce + 1) return [1, null, ...from(pages - atOnce + 1, atOnce)];
  return [1, null, page - 1, page, page + 1, null, pages];
}

/** Goes through a list that is read in pages, which are counted from 1. */
export function Pagination({
  label,
  page,
  pages,
  onPage,
}: {
  label: string;
  page: number;
  pages: number;
  onPage: (page: number) => void;
}) {
  const { t, i18n } = useTranslation('a11y');
  if (pages < 2) return null;
  const number = new Intl.NumberFormat(i18n.language);
  return (
    <nav aria-label={label} className="flex flex-wrap items-center justify-center gap-1">
      <IconButton
        label={t('previous_page')}
        icon={<ChevronLeft />}
        disabled={page <= 1}
        onClick={() => onPage(page - 1)}
      />
      {places(page, pages).map((one, at) =>
        one === null ? (
          <span
            key={`gap-${at}`}
            aria-hidden="true"
            className="min-w-9 text-center text-text-muted controller:min-w-12"
          >
            {GAP}
          </span>
        ) : (
          <Button
            key={one}
            variant="ghost"
            aria-label={t('page', { page: one })}
            aria-current={one === page ? 'page' : undefined}
            className="min-w-9 px-1 tabular-nums aria-[current=page]:bg-accent-subtle aria-[current=page]:text-accent aria-[current=page]:inset-ring aria-[current=page]:inset-ring-accent controller:min-w-12"
            onClick={() => {
              if (one !== page) onPage(one);
            }}
          >
            {number.format(one)}
          </Button>
        ),
      )}
      <IconButton
        label={t('next_page')}
        icon={<ChevronRight />}
        disabled={page >= pages}
        onClick={() => onPage(page + 1)}
      />
    </nav>
  );
}
