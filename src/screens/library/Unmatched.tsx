// SPDX-License-Identifier: GPL-3.0-or-later
// The folders no show was found for, and the dialog that names one (docs/04-local-library.md).
import { useQuery, useQueryClient, type UseQueryResult } from '@tanstack/react-query';
import { FolderOpen, Play } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { LocalGroup } from '../../api/bindings/LocalGroup';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { ASKED_ANEW } from '../../app/lifetimes';
import { Facts } from '../../components/Facts';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { IconButton } from '../../components/ui/IconButton';
import { Input } from '../../components/ui/Input';
import { ListRow } from '../../components/ui/ListRow';
import { Skeleton } from '../../components/ui/Skeleton';
import { showToast } from '../../components/ui/toasts';
import { useHeldError } from '../../components/useHeldError';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { showFilesQuery, useMatchLocalGroup } from '../../features/local/queries';
import { play } from '../../features/player/play';
import { cardFacts, titleLang } from '../../features/show/facts';
import { useNaming } from '../../features/show/named';

const ROW = 60;
/** How long the keys have to rest before anything is asked. */
const REST_MS = 300;

export function Unmatched({ groups }: { groups: UseQueryResult<LocalGroup[]> }) {
  const { t } = useTranslation('local');
  const error = useHeldError(groups);
  // The group stays while the dialog fades out.
  const [asked, setAsked] = useState<{ group: LocalGroup; open: boolean; openings: number }>();
  const match = (group: LocalGroup) =>
    setAsked((before) => ({ group, open: true, openings: (before?.openings ?? 0) + 1 }));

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
        <VirtualRows
          label={t('unmatched.list')}
          items={groups.data}
          keyOf={(group) => String(group.id)}
          rowHeight={ROW}
        >
          {(group) => <Row group={group} onMatch={() => match(group)} />}
        </VirtualRows>
      )}
      {asked && (
        <MatchDialog
          key={asked.openings}
          group={asked.group}
          open={asked.open}
          onClose={() => setAsked({ ...asked, open: false })}
        />
      )}
    </>
  );
}

function Row({ group, onMatch }: { group: LocalGroup; onMatch: () => void }) {
  const { t } = useTranslation('local');
  const client = useQueryClient();
  const name = group.parsed_title;

  /** The first file of the folder, which has them in the order of their episodes. */
  const withFirst = async (then: (file: { id: number; episode: string | null }) => unknown) => {
    try {
      const [first] = await client.query(showFilesQuery({ local: group.id }));
      if (first) await then(first);
    } catch (failed) {
      const { title, body } = errorText(toIpcError(failed));
      showToast({ level: 'danger', title, message: body });
    }
  };

  return (
    <ListRow
      onClick={onMatch}
      second={<span className="block truncate">{group.rel_path}</span>}
      actions={
        <>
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
            label={t('unmatched.reveal', { name })}
            icon={<FolderOpen />}
            onClick={() => void withFirst(({ id }) => commands.local_reveal_file(id))}
          />
        </>
      }
    >
      <span className="flex items-baseline justify-between gap-4">
        <span lang={titleLang(name)} title={name} className="min-w-0 truncate text-label">
          {name}
        </span>
        <span className="shrink-0 text-caption text-text-secondary">
          {group.match_status === 'needs_review' ? t('unmatched.needs_review') : t('unmatched.unmatched')}
        </span>
      </span>
    </ListRow>
  );
}

function MatchDialog({ group, open, onClose }: { group: LocalGroup; open: boolean; onClose: () => void }) {
  const { t } = useTranslation(['local', 'common', 'search']);
  const naming = useNaming();
  const [text, setText] = useState(group.parsed_title);
  const [asked, setAsked] = useState(group.parsed_title.trim());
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

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => !next && onClose()}
      title={t('unmatched.title', { name: group.parsed_title })}
      clampTitle
      busy={match.isPending}
      returnFocus={() => document.querySelector('h1')}
      actions={<DialogClose render={<Button disabled={match.isPending}>{t('common:cancel')}</Button>} />}
    >
      <div className="flex flex-col gap-4">
        <p className="text-text-secondary">{t('unmatched.body')}</p>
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
        {shows.error ? (
          <LoadError error={shows.error} busy={shows.isFetching} onAction={() => void shows.refetch()} />
        ) : (
          <ul aria-label={t('unmatched.results')} className="flex flex-col gap-1 empty:hidden">
            {shows.data?.map((info) => {
              const title = naming(info, '');
              return (
                <li key={info.anilist_id}>
                  <ListRow
                    second={<Facts facts={cardFacts(info)} />}
                    onClick={() =>
                      match.mutate({ groupId: group.id, anilistId: info.anilist_id }, { onSuccess: onClose })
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
