// SPDX-License-Identifier: GPL-3.0-or-later
// The folders no sure show was found for, and the dialog that names one (docs/04-local-library.md).
import { useQuery, useQueryClient, type UseQueryResult } from '@tanstack/react-query';
import i18next from 'i18next';
import { FolderOpen, ListVideo, Play, Search } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { LocalGroup } from '../../api/bindings/LocalGroup';
import type { UnmatchedFolder } from '../../api/bindings/UnmatchedFolder';
import { commands } from '../../api/commands';
import { frameOf } from '../../api/images';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { ASKED_ANEW } from '../../app/lifetimes';
import { toastError } from '../../app/toastError';
import { CARD } from '../../components/card';
import { CardGridSkeleton } from '../../components/CardGridSkeleton';
import { Facts } from '../../components/Facts';
import { LoadError } from '../../components/LoadError';
import { PosterCard } from '../../components/PosterCard';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { Input } from '../../components/ui/Input';
import { ListRow } from '../../components/ui/ListRow';
import { MenuItem } from '../../components/ui/Menu';
import { useHeldError } from '../../components/useHeldError';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { showFilesQuery, useMatchLocalGroup } from '../../features/local/queries';
import { useFirstFile } from '../../features/local/useFirstFile';
import { play } from '../../features/player/play';
import { cardFacts, FORMATS, titleLang } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { showPath } from '../../features/show/show';
import { CARD_BUTTON, CardWithButtons } from './CardWithButtons';

/** A first guess: a poster, what is said below it and the buttons. */
const CARD_HEIGHT = CARD.height + 72;
/** How long the keys have to rest before anything is asked. */
const REST_MS = 300;

const KINDS = { series: undefined, movie: 'MOVIE', ova: 'OVA', special: 'SPECIAL' } as const;

/** What tells folders of the same name apart. */
function folderFacts({ parsed_season: season, parsed_part: part, inferred_kind }: LocalGroup): string[] {
  const kind = KINDS[inferred_kind];
  return [
    season !== null && i18next.t('local:unmatched.season', { number: season }),
    part !== null && i18next.t('local:unmatched.part', { number: part }),
    kind && i18next.t(FORMATS[kind]),
  ].filter((fact): fact is string => !!fact);
}

export function Unmatched({ groups }: { groups: UseQueryResult<UnmatchedFolder[]> }) {
  const { t } = useTranslation('local');
  const error = useHeldError(groups);
  // The group stays while the dialog fades out.
  const [asked, setAsked] = useState<{ group: LocalGroup; at: number; open: boolean; openings: number }>();
  const match = (group: LocalGroup) =>
    setAsked((before) => ({
      group,
      at: groups.data?.findIndex((folder) => folder.group.id === group.id) ?? 0,
      open: true,
      openings: (before?.openings ?? 0) + 1,
    }));
  // What a show was found by, for the other folders of that name.
  const [words, setWords] = useState<ReadonlyMap<string, string>>(new Map());
  const list = useRef<HTMLDivElement>(null);
  /** The card the dialog came from, or the one that has taken its place: its button, where that opens the dialog. */
  const cardAt = (at: number) => {
    const card = list.current?.querySelector(`[aria-posinset="${Math.min(at + 1, groups.data?.length ?? 0)}"]`);
    return (
      card?.querySelector<HTMLElement>('[data-goes-on]') ??
      card?.querySelector('button') ??
      document.querySelector<HTMLElement>('h1')
    );
  };

  if (error && !groups.data) {
    return <LoadError error={error} busy={groups.isFetching} onAction={() => void groups.refetch()} />;
  }
  if (!groups.data) {
    return (
      <Waiting on="computer">
        <CardGridSkeleton />
      </Waiting>
    );
  }
  return (
    <>
      {groups.data.length === 0 ? (
        <p className="text-text-secondary">{t('unmatched.empty')}</p>
      ) : (
        <div ref={list}>
          <VirtualRows
            label={t('unmatched.list')}
            items={groups.data}
            keyOf={({ group }) => String(group.id)}
            cards="poster"
            rowHeight={CARD_HEIGHT}
            menu={(folder) => <FolderMenu folder={folder} onMatch={match} />}
          >
            {(folder) => <FolderCard folder={folder} onMatch={match} />}
          </VirtualRows>
        </div>
      )}
      {asked && (
        <MatchDialog
          key={asked.openings}
          group={asked.group}
          words={words.get(asked.group.parsed_title) ?? asked.group.parsed_title}
          onFound={(by) => setWords(new Map(words).set(asked.group.parsed_title, by))}
          returnFocus={() => cardAt(asked.at)}
          open={asked.open}
          onClose={() => setAsked({ ...asked, open: false })}
        />
      )}
    </>
  );
}

type Asked = (group: LocalGroup) => void;

/** What can be done with a folder, but for what its button does. */
function FolderMenu({ folder: { group, guess }, onMatch }: { folder: UnmatchedFolder; onMatch: Asked }) {
  const { t } = useTranslation('local');
  const client = useQueryClient();
  const navigate = useNavigate();
  const withFirst = useFirstFile();
  const folder = { local: group.id };
  return (
    <>
      <MenuItem icon={<Search />} onClick={() => onMatch(group)}>
        {guess ? t('unmatched.other') : t('unmatched.match')}
      </MenuItem>
      <MenuItem
        icon={<Play />}
        onClick={() =>
          void withFirst(folder, ({ id, episode }) =>
            play(
              client,
              { show: folder, title: group.parsed_title, episode: episode ?? '1', mode: 'sub', file_id: id },
              'beginning',
            ),
          )
        }
      >
        {t('unmatched.play')}
      </MenuItem>
      <MenuItem icon={<ListVideo />} onClick={() => void navigate(showPath(folder))}>
        {t('unmatched.episodes')}
      </MenuItem>
      <MenuItem
        icon={<FolderOpen />}
        onClick={() => void withFirst(folder, ({ id }) => commands.local_reveal_file(id))}
      >
        {t('open_folder')}
      </MenuItem>
    </>
  );
}

function FolderCard({ folder, onMatch }: { folder: UnmatchedFolder; onMatch: Asked }) {
  const { t } = useTranslation('local');
  const navigate = useNavigate();
  const naming = useNaming();
  const confirm = useMatchLocalGroup();
  const { group, guess } = folder;
  const { parsed_title: title, rel_path: path } = group;
  const facts = folderFacts(group);
  // Folders of one release differ only in these.
  const name = [title, ...facts].join(' ');
  const guessed = guess && naming(guess, '');
  const { data: files } = useQuery(showFilesQuery({ local: group.id }));
  const pictured = files?.find(({ kind }) => kind === 'episode') ?? files?.[0];
  // The widest alone: a poster shows the middle of a frame, which needs more than the width of the card.
  const cover = pictured && { src: frameOf(pictured.id).src };

  return (
    <CardWithButtons
      name={name}
      card={
        <PosterCard
          title={title}
          lang={titleLang(title)}
          facts={facts}
          image={cover}
          onClick={() => void navigate(showPath({ local: group.id }))}
        />
      }
      button={
        guess && guessed ? (
          <Button
            className={CARD_BUTTON}
            aria-label={t('unmatched.confirm_named', { title: guessed, name })}
            loading={confirm.isPending}
            onClick={() => confirm.mutate({ groupId: group.id, anilistId: guess.anilist_id }, { onError: toastError })}
          >
            {t('unmatched.confirm')}
          </Button>
        ) : (
          <Button
            className={CARD_BUTTON}
            data-goes-on=""
            aria-label={t('unmatched.match_named', { name })}
            onClick={() => onMatch(group)}
          >
            {t('unmatched.match')}
          </Button>
        )
      }
      menu={<FolderMenu folder={folder} onMatch={onMatch} />}
    >
      {guess && guessed && (
        <p title={guessed} className="line-clamp-2 text-caption wrap-anywhere text-text-secondary">
          <span lang={titleLang(guessed)}>{t('unmatched.guess', { title: guessed })}</span>{' '}
          <span className="ms-1">
            <Facts facts={cardFacts(guess)} />
          </span>
        </p>
      )}
      {path !== title && (
        <p title={path} className="truncate text-caption text-text-muted">
          {path}
        </p>
      )}
    </CardWithButtons>
  );
}

function MatchDialog({
  group,
  words,
  onFound,
  returnFocus,
  open,
  onClose,
}: {
  group: LocalGroup;
  /** What is searched for first. */
  words: string;
  /** Told what the chosen show was found by. */
  onFound: (by: string) => void;
  returnFocus: () => HTMLElement | null;
  open: boolean;
  onClose: () => void;
}) {
  const { t } = useTranslation(['local', 'common', 'search']);
  const naming = useNaming();
  const [text, setText] = useState(words);
  const [asked, setAsked] = useState(words.trim());
  const match = useMatchLocalGroup();
  const failed = match.error && errorText(toIpcError(match.error));
  useEffect(() => {
    const timer = setTimeout(() => setAsked(text.trim()), REST_MS);
    return () => clearTimeout(timer);
  }, [text]);
  const shows = useQuery({
    queryKey: ['catalog_search_metadata', asked],
    queryFn: () => commands.catalog_search_metadata(asked),
    staleTime: ASKED_ANEW,
    enabled: open && asked !== '',
  });
  const unfound = useHeldError(shows, asked);

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => !next && onClose()}
      title={t('unmatched.title', { name: group.parsed_title })}
      clampTitle
      busy={match.isPending}
      returnFocus={returnFocus}
      actions={<DialogClose render={<Button disabled={match.isPending}>{t('common:cancel')}</Button>} />}
    >
      <div className="flex flex-col gap-4">
        <div className="flex flex-col gap-1 text-text-secondary">
          <p>{t('unmatched.body')}</p>
          <p className="text-caption wrap-anywhere">
            <Facts facts={[...folderFacts(group), group.rel_path]} />
          </p>
        </div>
        <Input label={t('unmatched.search_placeholder')} value={text} onValueChange={setText} />
        {failed && (
          <p role="alert" className="text-danger">
            {failed.body}
          </p>
        )}
        <p role="status" className={shows.data?.length === 0 ? 'text-text-secondary' : 'sr-only'}>
          {shows.isFetching
            ? t('search:searching')
            : shows.data &&
              (shows.data.length > 0 ? t('search:count', { count: shows.data.length }) : t('unmatched.none'))}
        </p>
        {unfound ? (
          <LoadError error={unfound} busy={shows.isFetching} onAction={() => void shows.refetch()} />
        ) : (
          <ul aria-label={t('unmatched.results')} className="flex flex-col gap-1 empty:hidden">
            {shows.data?.map((info) => {
              const title = naming(info, '');
              return (
                <li key={info.anilist_id}>
                  <ListRow
                    second={<Facts facts={cardFacts(info)} />}
                    onClick={() =>
                      match.mutate(
                        { groupId: group.id, anilistId: info.anilist_id },
                        {
                          onSuccess: () => {
                            onFound(asked);
                            onClose();
                          },
                        },
                      )
                    }
                  >
                    <span lang={titleLang(title)} className="wrap-anywhere">
                      {title}
                    </span>
                  </ListRow>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </Dialog>
  );
}
