// SPDX-License-Identifier: GPL-3.0-or-later
import { useQuery } from '@tanstack/react-query';
import { RefreshCw } from 'lucide-react';
import { useRef, useState, type RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { Link, useLocation, useNavigate, useSearchParams } from 'react-router';
import { cn } from '../components/ui/cn';
import { Mark } from '../components/ui/Mark';
import { SearchField } from '../components/ui/SearchField';
import { Tooltip } from '../components/ui/Tooltip';
import { useScanStore } from '../features/local/scanStore';
import { recentSearchesQuery, searchFor, useKeepSearch } from '../features/search/recent';
import { isCurrent, PAGES, SETTINGS, type Page } from './pages';
import { SEARCH_FIELD } from './search';
import { useBarForm } from './useBarForm';

const BAR =
  'pointer-events-auto flex items-center rounded-full bg-surface-1 p-1.5 shadow-raised light:border light:border-border';

/** The two bars over every screen: the pages in one, and search, the marks and Settings in the other. */
export function TopNav() {
  const { t } = useTranslation(['nav', 'a11y']);
  const bar = useRef<HTMLElement>(null);
  const field = useRef<HTMLFormElement>(null);
  const form = useBarForm(bar, field);

  return (
    <header>
      {/* Around both bars, so that Settings is one of the pages here too. */}
      <nav
        ref={bar}
        data-form={form}
        aria-label={t('a11y:main_navigation')}
        className="group/bar flex items-center justify-between gap-4"
      >
        <div className={cn(BAR, 'shrink-0 gap-2 ps-3')}>
          <Mark className="size-7 shrink-0 text-text-secondary" />
          <ul className="flex gap-1">
            {PAGES.map((page) => (
              <li key={page.path}>
                <Item page={page} iconOnly={form === 'icons'} />
              </li>
            ))}
          </ul>
        </div>
        <div className={cn(BAR, 'min-w-0 gap-1')}>
          <ScanIndicator />
          <Search form={field} />
          <Item page={SETTINGS} iconOnly />
        </div>
      </nav>
    </header>
  );
}

function ScanIndicator() {
  const { t } = useTranslation('local');
  const progress = useScanStore((state) => state.progress);
  if (!progress || progress.phase === 'done') return null;

  const label =
    progress.phase === 'matching'
      ? t('scan_progress.matching_short', { total: progress.groups_total })
      : t('scan_progress.walking_short', { label: progress.root_label });

  return (
    <Link
      to="/library"
      aria-live="polite"
      className="flex h-9 shrink-0 items-center gap-1.5 rounded-full bg-accent-subtle px-3 text-caption font-medium text-accent hover:bg-accent/20"
    >
      <RefreshCw className="size-3.5 animate-spin" aria-hidden="true" />
      <span className="max-w-36 truncate">{label}</span>
    </Link>
  );
}

function Item({ page, iconOnly }: { page: Page; iconOnly: boolean }) {
  const { t } = useTranslation('nav');
  const { pathname } = useLocation();
  const { path, label, Icon } = page;
  const current = isCurrent(page, pathname);
  const always = page === SETTINGS;

  return (
    <Tooltip label={t(label)} disabled={!iconOnly}>
      <Link
        to={path}
        aria-current={current ? 'page' : undefined}
        // At a page of the screen it is open already: going to it would add to the history,
        // and Back would seem dead.
        onClick={(event) => {
          if (pathname.startsWith(`${path}/`)) event.preventDefault();
        }}
        className={cn(
          'flex h-9 min-w-9 shrink-0 items-center justify-center gap-2 rounded-full px-2 text-label whitespace-nowrap controller:h-12 controller:min-w-12',
          !always && 'px-3 group-data-[form=icons]/bar:px-2',
          current ? 'bg-accent-subtle text-accent' : 'text-text-secondary hover:bg-surface-3 hover:text-text',
        )}
      >
        <Icon
          className={cn(!always && 'group-data-[form=labels]/bar:hidden group-data-[form=short]/bar:hidden')}
          aria-hidden="true"
        />
        <span className={always ? 'sr-only' : 'group-data-[form=icons]/bar:sr-only'}>{t(label)}</span>
      </Link>
    </Tooltip>
  );
}

function Search({ form }: { form: RefObject<HTMLFormElement | null> }) {
  const { t } = useTranslation(['a11y', 'common', 'search']);
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const [params] = useSearchParams();
  // What the address searches for. The field follows it, on Back as well.
  const query = pathname === '/search' ? (params.get('q') ?? '') : '';
  const [text, setText] = useState(query);
  const [followed, setFollowed] = useState(query);
  if (query !== followed) {
    setFollowed(query);
    setText(query);
  }
  const recent = useQuery(recentSearchesQuery);
  const keep = useKeepSearch();
  const search = (q: string) => {
    keep(q);
    void navigate(
      q ? searchFor(q) : '/search',
      // The same search again takes its own place in the history, or Back would seem dead.
      { replace: pathname === '/search' && q === query },
    );
  };

  return (
    <form
      ref={form}
      role="search"
      className="w-112 min-w-0"
      onSubmit={(event) => {
        event.preventDefault();
        search(text.trim());
      }}
    >
      <SearchField
        id={SEARCH_FIELD}
        label={t('search')}
        placeholder={t('common:search_placeholder')}
        value={text}
        onValueChange={setText}
        suggestions={recent.data ?? []}
        suggestionsLabel={t('search:recent')}
        onPick={search}
      />
    </form>
  );
}
