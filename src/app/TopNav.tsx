// SPDX-License-Identifier: GPL-3.0-or-later
import { useQuery } from '@tanstack/react-query';
import { ChevronDown, RefreshCw, Settings, UserRound } from 'lucide-react';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link, useLocation, useNavigate, useSearchParams } from 'react-router';
import { useBarStore } from '../components/barStore';
import { Avatar } from '../components/ui/Avatar';
import { cn } from '../components/ui/cn';
import { IconButton } from '../components/ui/IconButton';
import { Mark } from '../components/ui/Mark';
import { Menu, MenuLink } from '../components/ui/Menu';
import { SearchField } from '../components/ui/SearchField';
import { Tooltip } from '../components/ui/Tooltip';
import { useScanStore } from '../features/local/scanStore';
import { recentSearchesQuery, searchFor, useKeepSearch } from '../features/search/recent';
import { inSettings, isCurrent, MAIN_BAR, PAGES, type Page } from './pages';
import { SEARCH_FIELD } from './search';

/**
 * The one bar over every screen: the mark and the pages, then search and the menu with the
 * settings. It gives way by the layout class: the pages are in a menu, then icons, then have all
 * their labels.
 */
export function TopNav() {
  const { t } = useTranslation(['nav', 'a11y']);
  const overArt = useBarStore((state) => state.overArt);

  return (
    <header className="relative z-(--z-bar)">
      <div
        aria-hidden="true"
        className={cn(
          'absolute inset-0 border-b border-border bg-surface-1 transition-opacity duration-(--duration-base) ease-standard',
          overArt && 'opacity-0',
        )}
      />
      <nav
        id={MAIN_BAR}
        aria-label={t('a11y:main_navigation')}
        data-over-art={overArt || undefined}
        className="group/bar pointer-events-auto relative flex h-(--bar-height) items-center gap-2 px-(--page-padding) data-over-art:[--color-focus:var(--color-on-video)]"
      >
        <Mark className="me-1 size-7 shrink-0 text-text-secondary group-data-over-art/bar:text-on-video" />
        <ul className="hidden min-w-0 gap-1 @sm:flex">
          {PAGES.map((page) => (
            <li key={page.path} className="flex min-w-0">
              <Item page={page} />
            </li>
          ))}
        </ul>
        <BrowseMenu />
        <div className="flex flex-1 items-center justify-end gap-2">
          <ScanIndicator />
          <Search />
          <ProfileMenu />
        </div>
      </nav>
    </header>
  );
}

/** What an item of the bar looks like, on the bar and over a picture. */
const ITEM =
  'relative flex h-9 min-w-9 items-center justify-center gap-2 rounded-full px-2 text-label whitespace-nowrap controller:h-12 controller:min-w-12';
const REST =
  'text-text-secondary hover:bg-surface-3 hover:text-text group-data-over-art/bar:text-on-video group-data-over-art/bar:hover:bg-video/40';
const CURRENT =
  'bg-accent-subtle text-accent group-data-over-art/bar:bg-transparent group-data-over-art/bar:text-on-video group-data-over-art/bar:after:absolute group-data-over-art/bar:after:inset-x-3 group-data-over-art/bar:after:bottom-0 group-data-over-art/bar:after:h-0.5 group-data-over-art/bar:after:rounded-full group-data-over-art/bar:after:bg-on-video';

function Item({ page }: { page: Page }) {
  const { t } = useTranslation('nav');
  const { pathname } = useLocation();
  const words = useRef<HTMLSpanElement>(null);
  const { path, label, Icon } = page;
  const current = isCurrent(page, pathname);

  return (
    // Words that are only read out, or cut, are narrower than they would be.
    <Tooltip
      label={t(label)}
      needed={() => words.current !== null && words.current.scrollWidth > words.current.clientWidth}
    >
      <Link
        to={path}
        aria-current={current ? 'page' : undefined}
        className={cn(ITEM, '@md:px-3', current ? cn(CURRENT, 'px-3') : REST)}
      >
        <Icon aria-hidden="true" />
        <span ref={words} className={cn('truncate', !current && 'sr-only @md:not-sr-only @md:truncate')}>
          {t(label)}
        </span>
      </Link>
    </Tooltip>
  );
}

/** All pages, where there is no room for an item each. */
function BrowseMenu() {
  const { t } = useTranslation('nav');
  const { pathname } = useLocation();
  const current = PAGES.some((page) => isCurrent(page, pathname));

  return (
    <Menu
      trigger={
        <button
          type="button"
          aria-current={current || undefined}
          className={cn(ITEM, 'shrink-0 px-3 @sm:hidden', current ? CURRENT : REST)}
        >
          {t('browse')}
          <ChevronDown aria-hidden="true" />
        </button>
      }
    >
      {PAGES.map((page) => (
        <MenuLink
          key={page.path}
          render={<Link to={page.path} />}
          icon={<page.Icon />}
          current={isCurrent(page, pathname)}
        >
          {t(page.label)}
        </MenuLink>
      ))}
    </Menu>
  );
}

const ACCOUNTS = '/settings/trackers';

function ProfileMenu() {
  const { t } = useTranslation('nav');
  const { pathname } = useLocation();
  const current = inSettings(pathname);
  const atAccounts = pathname === ACCOUNTS;

  return (
    <Menu
      trigger={
        <IconButton
          label={t('profile')}
          icon={
            <Avatar className="group-aria-[current]/profile:bg-accent-subtle group-aria-[current]/profile:text-accent" />
          }
          aria-current={current || undefined}
          className="group/profile"
        />
      }
    >
      <MenuLink render={<Link to={ACCOUNTS} />} icon={<UserRound />} current={atAccounts}>
        {t('accounts')}
      </MenuLink>
      <MenuLink
        // On one of its pages it is open already: going to it would add to the history, and Back
        // would seem dead.
        render={<Link to="/settings" onClick={(event) => current && !atAccounts && event.preventDefault()} />}
        icon={<Settings />}
        current={current && !atAccounts}
      >
        {t('settings')}
      </MenuLink>
    </Menu>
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
      className="flex h-9 min-w-9 shrink-0 items-center justify-center gap-1.5 rounded-full bg-accent-subtle px-2 text-caption font-medium text-accent group-data-over-art/bar:bg-video/40 group-data-over-art/bar:text-on-video hover:bg-accent/20 @md:px-3 controller:h-12 controller:min-w-12"
    >
      <RefreshCw className="size-3.5 animate-spin" aria-hidden="true" />
      <span className="sr-only @md:not-sr-only @md:max-w-36 @md:truncate">{label}</span>
    </Link>
  );
}

function Search() {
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
      role="search"
      className="max-w-96 min-w-32 flex-1"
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
