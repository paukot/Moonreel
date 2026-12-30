// SPDX-License-Identifier: GPL-3.0-or-later
// The folders no sure show was found for, and the dialog that names one (docs/04-local-library.md).
import { useQuery, useQueryClient, type UseQueryResult } from '@tanstack/react-query';
import i18next from 'i18next';
import { Check, FolderOpen, ListVideo, Play } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { LocalGroup } from '../../api/bindings/LocalGroup';
import type { UnmatchedFolder } from '../../api/bindings/UnmatchedFolder';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { ASKED_ANEW } from '../../app/lifetimes';
import { toastError } from '../../app/toastError';
import { Facts } from '../../components/Facts';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { IconButton } from '../../components/ui/IconButton';
import { Input } from '../../components/ui/Input';
import { ListRow } from '../../components/ui/ListRow';
import { Skeleton } from '../../components/ui/Skeleton';
import { useHeldError } from '../../components/useHeldError';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { showFilesQuery, useMatchLocalGroup } from '../../features/local/queries';
import { play } from '../../features/player/play';
import { cardFacts, FORMATS, titleLang } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';
import { showPath } from '../../features/show/show';

const ROW = 60;
/** With the line that names the guess. */
const GUESSED_ROW = 78;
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
  const match = (group: LocalGroup, at: number) =>
    setAsked((before) => ({ group, at, open: true, openings: (before?.openings ?? 0) + 1 }));
  // What a show was found by, for the other folders of that name.
  const [words, setWords] = useState<ReadonlyMap<string, string>>(new Map());
  const list = useRef<HTMLDivElement>(null);
  /** The row the dialog came from, or the one that has taken its place. */
  const rowAt = (at: number) =>
    list.current?.querySelector<HTMLElement>(
      `[aria-posinset="${Math.min(at + 1, groups.data?.length ?? 0)}"] button`,
    ) ?? document.querySelector<HTMLElement>('h1');

  if (error && !groups.data) {
    return <LoadError error={error} busy={groups.isFetching} onAction={() => void groups.refetch()} />;
  }
  if (!groups.data) {
    return (
      <Waiting on="computer">
        <div className="flex flex-col gap-2">
          {Array.from({ length: 4 }, (_, at) => (
            <Skeleton key={at} className="h-14 w-full rounded-sm" />
          ))}
        </div>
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
            rowHeight={({ guess }) => (guess ? GUESSED_ROW : ROW)}
          >
            {(folder) => <Row folder={folder} onMatch={() => match(folder.group, groups.data.indexOf(folder))} />}
          </VirtualRows>
        </div>
      )}
      {asked && (
        <MatchDialog
          key={asked.openings}
          group={asked.group}
          words={words.get(asked.group.parsed_title) ?? asked.group.parsed_title}
          onFound={(by) => setWords(new Map(words).set(asked.group.parsed_title, by))}
          returnFocus={() => rowAt(asked.at)}
          open={asked.open}
          onClose={() => setAsked({ ...asked, open: false })}
        />
      )}
    </>
  );
}

function Row({ folder: { group, guess }, onMatch }: { folder: UnmatchedFolder; onMatch: () => void }) {
  const { t } = useTranslation('local');
  const client = useQueryClient();
  const navigate = useNavigate();
  const naming = useNaming();
  const confirm = useMatchLocalGroup();
  const name = group.parsed_title;
  const guessed = guess && naming(guess, '');

  /** The first file of the folder, which has them in the order of their episodes. */
  const withFirst = async (then: (file: { id: number; episode: string | null }) => unknown) => {
    try {
      const [first] = await client.query(showFilesQuery({ local: group.id }));
      if (first) await then(first);
    } catch (failed) {
      toastError(failed);
    }
  };

  return (
    <ListRow
      onClick={onMatch}
      second={
        <>
          {guess && guessed && (
            <span className="block truncate text-text-secondary">
              <span lang={titleLang(guessed)}>{t('unmatched.guess', { title: guessed })}</span>{' '}
              <span className="ms-2">
                <Facts facts={cardFacts(guess)} />
              </span>
            </span>
          )}
          <span className="block truncate">{group.rel_path}</span>
        </>
      }
      actions={
        <>
          {guess && guessed && (
            <Button
              icon={<Check />}
              aria-label={t('unmatched.confirm_named', { title: guessed, name })}
              loading={confirm.isPending}
              onClick={() =>
                confirm.mutate({ groupId: group.id, anilistId: guess.anilist_id }, { onError: toastError })
              }
            >
              {t('unmatched.confirm')}
            </Button>
          )}
          <IconButton
            label={t('unmatched.play', { name })}
            icon={<Play />}
            onClick={() =>
              void withFirst(({ id, episode }) =>
                play(
                  client,
                  { show: { local: group.id }, title: name, episode: episode ?? '1', mode: 'sub', file_id: id },
                  'beginning',
                ),
              )
            }
          />
          <IconButton
            label={t('unmatched.episodes', { name })}
            icon={<ListVideo />}
            onClick={() => void navigate(showPath({ local: group.id }))}
          />
          <IconButton
            label={t('unmatched.reveal', { name })}
            icon={<FolderOpen />}
            onClick={() => void withFirst(({ id }) => commands.local_reveal_file(id))}
          />
        </>
      }
    >
      <span className="flex items-baseline justify-between gap-4">
        <span className="flex min-w-0 items-baseline gap-3">
          <span lang={titleLang(name)} title={name} className="min-w-0 truncate text-label">
            {name}
          </span>
          <span className="shrink-0 text-caption text-text-secondary">
            <Facts facts={folderFacts(group)} />
          </span>
        </span>
        <span className="shrink-0 text-caption text-text-secondary">
          {group.match_status === 'needs_review' ? t('unmatched.needs_review') : t('unmatched.unmatched')}
        </span>
      </span>
    </ListRow>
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
