// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → General, "Home rows": which rows Home has and in what order (`home.rows`, docs/09).
// They are moved by buttons and not by dragging, so that every input can do it.
import { ChevronDown, ChevronUp, CircleAlert } from 'lucide-react';
import { useId, useLayoutEffect, useRef, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { HomeRow } from '../../api/bindings/HomeRow';
import { SettingGroup } from '../../components/SettingGroup';
import { IconButton } from '../../components/ui/IconButton';
import { Switch } from '../../components/ui/Switch';
import { arranged, NEEDS, ROW_NAMES } from '../../features/home/arrange';
import { trackerAccountsQuery } from '../../features/trackers/queries';
import { useSetting } from './useSetting';

export function HomeRows() {
  const { t } = useTranslation(['settings', 'home']);
  const id = useId();
  const { value, write, error } = useSetting('home.rows');
  const accounts = useQuery(trackerAccountsQuery).data ?? [];
  const all = arranged(value);
  // The others keep their places, for an account to come.
  const places = all.filter(({ row }) => !NEEDS[row] || accounts.some(({ tracker }) => tracker === NEEDS[row]));
  const [said, setSaid] = useState('');
  const list = useRef<HTMLUListElement>(null);
  /** The row whose button was pressed, where it goes, and by which button. The focus goes along. */
  const moved = useRef<{ row: HomeRow; to: number; by: -1 | 1 }>(undefined);

  // At an end of the list the button that was pressed can do no more: the other one has the focus then.
  useLayoutEffect(() => {
    if (!moved.current) return;
    const { row, to, by } = moved.current;
    if (places[to]?.row !== row) return;
    moved.current = undefined;
    const buttons = list.current?.querySelectorAll<HTMLButtonElement>(`[data-row="${row}"] button`);
    const [up, down] = buttons ?? [];
    const [pressed, other] = by < 0 ? [up, down] : [down, up];
    (pressed?.disabled ? other : pressed)?.focus();
  });

  function move(at: number, by: -1 | 1) {
    const place = places[at];
    const other = places[at + by];
    if (!place || !other) return;
    const next = all.filter((one) => one !== place);
    next.splice(all.indexOf(other), 0, place);
    moved.current = { row: place.row, to: at + by, by };
    write(next);
    setSaid(t('general.home_rows.moved', { row: t(ROW_NAMES[place.row]), place: at + by + 1, count: places.length }));
  }

  return (
    <>
      <SettingGroup ref={list} title={t('general.home_rows.title')} note={t('general.home_rows.note')}>
        {places.map(({ row, shown }, at) => {
          const name = t(ROW_NAMES[row]);
          return (
            <li key={row} data-row={row} className="flex items-center gap-2 px-5 py-2">
              <span id={`${id}${row}`} className="min-w-0 flex-1 font-medium wrap-anywhere">
                {name}
              </span>
              <IconButton
                label={t('general.home_rows.up', { row: name })}
                icon={<ChevronUp />}
                disabled={at === 0}
                onClick={() => move(at, -1)}
              />
              <IconButton
                label={t('general.home_rows.down', { row: name })}
                icon={<ChevronDown />}
                disabled={at === places.length - 1}
                onClick={() => move(at, 1)}
              />
              <Switch
                aria-labelledby={`${id}${row}`}
                checked={shown}
                onChange={(next) => write(all.map((place) => (place.row === row ? { row, shown: next } : place)))}
              />
            </li>
          );
        })}
      </SettingGroup>
      <p role="status" className="sr-only">
        {said}
      </p>
      {error && (
        <p role="alert" className="flex items-center gap-1 text-caption text-danger">
          <CircleAlert className="size-4" />
          {error}
        </p>
      )}
    </>
  );
}
