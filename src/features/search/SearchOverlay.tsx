// SPDX-License-Identifier: GPL-3.0-or-later
// The search that lies over the page (docs/02, Search): what is found while the user types, or what
// was searched before.
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import {
  Building2,
  ExternalLink,
  FolderPlus,
  RefreshCw,
  Search,
  Settings,
  UserRound,
  type LucideIcon,
} from 'lucide-react';
import { useEffect, useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Link, useNavigate, type To } from 'react-router';
import type { PersonRef } from '../../api/bindings/PersonRef';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { commands } from '../../api/commands';
import { coverOf } from '../../api/images';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { ASKED_ANEW } from '../../app/lifetimes';
import { PAGES } from '../../app/pages';
import { useSearchStore } from '../../app/search';
import { Facts } from '../../components/Facts';
import { Picture } from '../../components/Picture';
import { Input } from '../../components/ui/Input';
import { Palette } from '../../components/ui/Palette';
import { Skeleton } from '../../components/ui/Skeleton';
import { showToast } from '../../components/ui/toasts';
import { Waiting } from '../../components/Waiting';
import { browsePath } from '../browse/filters';
import { useAddFolder } from '../local/useAddFolder';
import { cardFacts, titleLang } from '../show/facts';
import { useNaming } from '../show/named';
import { showPath } from '../show/show';
import { RecentSearches } from './RecentSearches';
import { RESULT } from './result';
import { recentSearchesQuery, useKeepSearch } from './recent';

/** How long the keys have to rest before AniList is asked. */
const REST_MS = 250;
/** One letter fits half of what there is. */
const LEAST = 2;

const close = () => useSearchStore.setState({ open: false });

export function SearchOverlay() {
  const { t } = useTranslation('nav');
  const open = useSearchStore((state) => state.open);
  const [text, setText] = useState('');
  const navigate = useNavigate();
  const keep = useKeepSearch();
  // The player has no search: it is not to be there again after it.
  useEffect(() => close, []);
  // Each opening begins empty: what was searched before is offered.
  const [was, setWas] = useState(open);
  if (was !== open) {
    setWas(open);
    if (open) setText('');
  }
  const words = text.trim();
  // Here and not with the results: what is begun goes on after they are gone.
  const folder = useAddFolder();

  return (
    <Palette
      open={open}
      onOpenChange={(next) => !next && close()}
      title={t('search')}
      field={
        <form
          role="search"
          onSubmit={(event) => {
            event.preventDefault();
            keep(words);
            close();
            void navigate(browsePath({ text: words }));
          }}
        >
          <Field text={text} onChange={setText} />
        </form>
      }
    >
      {words ? <Found words={words} folder={folder} /> : <Before />}
    </Palette>
  );
}

function Field({ text, onChange }: { text: string; onChange: (text: string) => void }) {
  const { t } = useTranslation(['a11y', 'common']);
  return (
    <Input
      type="search"
      label={t('search')}
      hideLabel
      icon={<Search />}
      placeholder={t('common:search_placeholder')}
      autoComplete="off"
      value={text}
      onValueChange={onChange}
    />
  );
}

function Before() {
  const { t } = useTranslation('search');
  const recent = useQuery(recentSearchesQuery);
  if (recent.isPending) return null;
  return recent.data?.length ? (
    <RecentSearches queries={recent.data} onPick={close} />
  ) : (
    <p className="px-3 py-2 text-text-secondary">{t('empty')}</p>
  );
}

/** The value once it has stayed the same for a while. */
function useRested(value: string): string {
  const [rested, setRested] = useState('');
  useEffect(() => {
    const timer = setTimeout(() => setRested(value), REST_MS);
    return () => clearTimeout(timer);
  }, [value]);
  return rested;
}

const plain = (text: string) => text.toLowerCase().normalize('NFKD');

type Folder = ReturnType<typeof useAddFolder>;

function Found({ words, folder }: { words: string; folder: Folder }) {
  const { t } = useTranslation('search');
  const rested = useRested(words);
  const own = useQuery({
    queryKey: ['catalog_search_own', words],
    queryFn: () => commands.catalog_search_own(words),
    placeholderData: keepPreviousData,
    gcTime: ASKED_ANEW,
  });
  const asked = rested.length >= LEAST;
  const found = useQuery({
    queryKey: ['catalog_search', rested],
    queryFn: async ({ signal }) => {
      const answer = await commands.catalog_search(rested);
      // It gave way to a later search, and is asked again when it is come back to.
      signal.throwIfAborted();
      return answer;
    },
    enabled: asked,
    placeholderData: keepPreviousData,
    staleTime: ASKED_ANEW,
    gcTime: ASKED_ANEW,
  });

  const { on_disk = [], on_list = [] } = own.data ?? {};
  const owned = new Set([...on_disk, ...on_list].map(({ show }) => show.anilist_id));
  const { shows = [], studios = [], people = [] } = (asked && found.data) || {};
  const others = shows.filter(({ show }) => !owned.has(show.anilist_id));
  const places = usePlaces(words, folder);
  const count = on_disk.length + on_list.length + others.length + studios.length + people.length + places.length;
  const asking = words.length >= LEAST && (rested !== words || found.isFetching);
  const waiting = asking && !found.data && !found.error;
  const keep = useKeepSearch();
  const picked = () => {
    keep(words);
    close();
  };
  const listOf = (cards: readonly ShowCard[]) =>
    cards.map((card) => <ShowResult key={card.show.anilist_id} card={card} onPick={picked} />);

  return (
    <>
      <p role="status" className="sr-only">
        {asking ? t('searching') : count > 0 ? t('count', { count }) : t('none', { query: words })}
      </p>
      <Group name={t('groups.on_disk')}>{listOf(on_disk)}</Group>
      <Group name={t('groups.on_list')}>{listOf(on_list)}</Group>
      <Group name={t('groups.anilist')}>
        {found.error && !asking ? (
          <p className="px-3 py-2 text-text-secondary">{errorText(toIpcError(found.error)).body}</p>
        ) : waiting ? (
          <Waiting on="anilist">
            <Skeleton className="mx-3 h-12" />
            <Skeleton className="mx-3 h-12" />
          </Waiting>
        ) : (
          listOf(others)
        )}
        <Result to={browsePath({ text: words })} onPick={picked} picture={<Mark Icon={Search} />}>
          {t('all', { query: words })}
        </Result>
      </Group>
      <Group name={t('groups.makers')}>
        {studios.map((studio) => (
          <Result
            key={`studio-${studio.id}`}
            to={browsePath({ studio })}
            onPick={picked}
            picture={<Mark Icon={Building2} />}
            second={t('studio')}
          >
            {studio.name}
          </Result>
        ))}
        {people.map((person) => (
          <PersonResult key={`person-${person.id}`} person={person} onPick={picked} />
        ))}
      </Group>
      <Group name={t('groups.places')}>
        {places.map(({ name, Icon, to, act }) => (
          <Result
            key={name}
            to={to}
            onPick={() => {
              close();
              act?.();
            }}
            picture={<Mark Icon={Icon} />}
          >
            {name}
          </Result>
        ))}
      </Group>
    </>
  );
}

interface Place {
  name: string;
  Icon: LucideIcon;
  to?: To;
  act?: () => void;
}

/** The pages of the app and what can be done from anywhere, by their names. */
function usePlaces(words: string, folder: Folder): Place[] {
  const { t } = useTranslation(['nav', 'local']);
  const all: Place[] = [
    ...PAGES.map(({ path, label, Icon }) => ({ name: t(label), Icon, to: path })),
    { name: t('accounts'), Icon: UserRound, to: '/settings/trackers' },
    { name: t('settings'), Icon: Settings, to: '/settings' },
    { name: t('local:add_folder'), Icon: FolderPlus, act: folder.add },
    { name: t('local:scan'), Icon: RefreshCw, act: folder.scan },
  ];
  return all.filter(({ name }) => plain(name).includes(plain(words)));
}

/** A heading with what is under it, or nothing while there is nothing. */
function Group({ name, children }: { name: string; children: ReactNode }) {
  const id = useId();
  if (Array.isArray(children) && children.flat().filter(Boolean).length === 0) return null;
  return (
    <section aria-labelledby={id} className="flex flex-col">
      <h3 id={id} className="px-3 py-1 text-caption text-text-muted">
        {name}
      </h3>
      {children}
    </section>
  );
}

const Mark = ({ Icon }: { Icon: LucideIcon }) => <Icon className="text-text-muted" />;

/** Leads somewhere, or does something. */
function Result({
  to,
  onPick,
  picture,
  second,
  lang,
  children,
}: {
  to?: To;
  onPick: () => void;
  picture: ReactNode;
  second?: ReactNode;
  lang?: string;
  children: ReactNode;
}) {
  const inside = (
    <>
      <span className="flex w-8 shrink-0 justify-center">{picture}</span>
      <span className="flex min-w-0 flex-1 flex-col">
        <span lang={lang} className="line-clamp-2">
          {children}
        </span>
        {second && <span className="truncate text-caption text-text-secondary">{second}</span>}
      </span>
    </>
  );
  return to === undefined ? (
    <button type="button" data-result="" onClick={onPick} className={RESULT}>
      {inside}
    </button>
  ) : (
    <Link to={to} data-result="" onClick={onPick} className={RESULT}>
      {inside}
    </Link>
  );
}

function ShowResult({ card, onPick }: { card: ShowCard; onPick: () => void }) {
  const naming = useNaming();
  const { show } = card;
  const { info, anilist_id: id } = show;
  const title = naming(info, show.title);
  return (
    <Result
      to={showPath({ anilist: id })}
      onPick={onPick}
      lang={titleLang(title)}
      picture={
        <span
          className="h-12 w-8 overflow-hidden rounded-sm bg-surface-3"
          style={{ backgroundColor: info?.cover_color ?? undefined }}
        >
          {info?.poster && <Picture image={coverOf(id)} width={8} className="size-full" />}
        </span>
      }
      second={info && <Facts facts={cardFacts(info)} />}
    >
      {title}
    </Result>
  );
}

/** Their page is on AniList, and opens in the browser. */
function PersonResult({ person, onPick }: { person: PersonRef; onPick: () => void }) {
  const { t } = useTranslation('search');
  return (
    <Result
      onPick={() => {
        onPick();
        commands.app_open_external(`https://anilist.co/staff/${person.id}`).catch((error: unknown) => {
          const { title, body } = errorText(toIpcError(error));
          showToast({ level: 'danger', title, message: body });
        });
      }}
      picture={<Mark Icon={ExternalLink} />}
      second={t('person')}
      lang={titleLang(person.name)}
    >
      {person.name}
    </Result>
  );
}
