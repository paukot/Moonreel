// SPDX-License-Identifier: GPL-3.0-or-later
// What stands in the search before anything is typed (docs/02, Search).
import { useQueryClient } from '@tanstack/react-query';
import { History, Trash2, X } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { IconButton } from '../../components/ui/IconButton';
import { showToast } from '../../components/ui/toasts';
import { browsePath } from '../browse/filters';
import { recentSearchesQuery, useKeepSearch } from './recent';
import { RESULT } from './result';

export function RecentSearches({ queries, onPick }: { queries: string[]; onPick: () => void }) {
  const { t } = useTranslation(['search', 'common']);
  const client = useQueryClient();
  const keep = useKeepSearch();
  const [clearing, setClearing] = useState(false);
  const list = useRef<HTMLUListElement>(null);
  // Where a removed search stood, until the list is drawn without it.
  const removed = useRef<number>(undefined);
  useLayoutEffect(() => {
    const at = removed.current;
    removed.current = undefined;
    if (at === undefined || document.activeElement !== document.body) return;
    const buttons = list.current?.querySelectorAll('button');
    buttons?.[Math.min(at, buttons.length - 1)]?.focus();
  }, [queries]);
  const forget = async (change: () => Promise<unknown>) => {
    try {
      await change();
    } catch (error) {
      const { title, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: body });
    }
    await client.invalidateQueries({ queryKey: recentSearchesQuery.queryKey });
  };

  return (
    <section aria-labelledby="recent" className="flex flex-col gap-1">
      <div className="flex flex-wrap items-center justify-between gap-4 ps-3">
        <h3 id="recent" className="text-caption text-text-muted">
          {t('recent')}
        </h3>
        <Button variant="ghost" icon={<Trash2 />} onClick={() => setClearing(true)}>
          {t('clear_all')}
        </Button>
      </div>
      <ul ref={list} className="flex flex-col">
        {queries.map((query, at) => (
          <li key={query} className="flex items-center gap-1">
            <Link
              to={browsePath({ text: query })}
              data-result=""
              onClick={() => {
                keep(query);
                onPick();
              }}
              className={RESULT}
            >
              <History className="shrink-0 text-text-muted" />
              {query}
            </Link>
            <IconButton
              label={t('forget', { query })}
              icon={<X />}
              onClick={() => {
                removed.current = at;
                void forget(() => commands.history_forget_search(query));
              }}
            />
          </li>
        ))}
      </ul>
      <Dialog
        open={clearing}
        onOpenChange={setClearing}
        title={t('clear_title')}
        actions={
          <>
            <DialogClose render={<Button />}>{t('common:cancel')}</DialogClose>
            <Button
              variant="danger"
              onClick={() => {
                setClearing(false);
                void forget(() => commands.history_clear('searches'));
              }}
            >
              {t('clear')}
            </Button>
          </>
        }
      >
        {t('clear_body')}
      </Dialog>
    </section>
  );
}
