// SPDX-License-Identifier: GPL-3.0-or-later
// What the folders of the library hold (docs/02, My Library; docs/04-local-library.md).
import { useQuery } from '@tanstack/react-query';
import { FolderPlus, HardDrive, RefreshCw, Trash2 } from 'lucide-react';
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import type { LibraryRoot } from '../../api/bindings/LibraryRoot';
import { Facts } from '../../components/Facts';
import { LoadError } from '../../components/LoadError';
import { ScreenHeading } from '../../components/ScreenHeading';
import { sendOff } from '../../components/sendOff';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { IconButton } from '../../components/ui/IconButton';
import { Tabs } from '../../components/ui/Tabs';
import { showToast } from '../../components/ui/toasts';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import {
  localRootsQuery,
  localShowsQuery,
  localUnmatchedQuery,
  usePurgeMissingFiles,
  useLocalAvailabilityMap,
  useRemoveLibraryRoot,
} from '../../features/local/queries';
import { useScanStore } from '../../features/local/scanStore';
import { episodesHere, useShelfStore } from '../../features/local/shelf';
import { useAddFolder } from '../../features/local/useAddFolder';
import { byteSize } from '../../features/units';
import { DiskUse } from './DiskUse';
import { Shelf } from './Shelf';
import { Unmatched } from './Unmatched';

export function LocalLibraryScreen() {
  const { t } = useTranslation('local');
  const tab = useShelfStore((state) => state.tab);
  const roots = useQuery(localRootsQuery);
  const shows = useQuery(localShowsQuery);
  const unmatched = useQuery(localUnmatchedQuery);
  const folder = useAddFolder();
  const failed = useHeldError(roots);
  const hasRoots = !!roots.data?.length;

  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <ScreenHeading>{t('title')}</ScreenHeading>
        <div className="flex flex-wrap items-center gap-2">
          <Button icon={<FolderPlus />} loading={folder.adding} onClick={folder.add}>
            {t('add_folder')}
          </Button>
          {hasRoots && (
            <Button variant="primary" icon={<RefreshCw />} loading={folder.scanning} onClick={folder.scan}>
              {folder.scanning ? t('scanning') : t('scan')}
            </Button>
          )}
        </div>
      </div>

      {failed && !roots.data ? (
        <LoadError error={failed} busy={roots.isFetching} onAction={() => void roots.refetch()} />
      ) : roots.data && !hasRoots ? (
        <EmptyState
          message={t('no_folders')}
          action={
            <Button variant="primary" icon={<FolderPlus />} onClick={folder.add}>
              {t('add_folder')}
            </Button>
          }
        />
      ) : (
        <>
          {roots.data && <Folders roots={roots.data} />}
          <Tabs
            label={t('title')}
            variant="segment"
            value={tab}
            onChange={(next) => useShelfStore.setState({ tab: next as typeof tab })}
            tabs={[
              { value: 'shows', label: t('views.shows') },
              { value: 'disk', label: t('views.disk') },
              { value: 'unmatched', label: t('views.unmatched', { count: unmatched.data?.length ?? 0 }) },
            ]}
          >
            <div className="pt-2">
              {tab === 'shows' && <Shelf shows={shows} roots={roots.data ?? []} />}
              {tab === 'disk' && <DiskUse shows={shows} roots={roots.data ?? []} />}
              {tab === 'unmatched' && <Unmatched groups={unmatched} />}
            </div>
          </Tabs>
        </>
      )}
    </div>
  );
}

/** What a scan is doing, while one runs. */
function ScanLine() {
  const { t } = useTranslation('local');
  const { progress, lasting } = useScanStore();
  return (
    // Always there: a region that arrives with its text is not read out. It takes the room that is
    // left in its line and no more, so that nothing moves.
    <div role="status" className="min-w-0 flex-1 basis-0">
      {lasting && progress && (
        <p className="flex items-center gap-2 text-caption">
          <RefreshCw className="size-4 shrink-0 animate-spin text-accent" aria-hidden="true" />
          <span className="truncate">
            {progress.phase === 'matching'
              ? t('scan_progress.matching', { files: progress.files_seen, total: progress.groups_total })
              : t('scan_progress.walking')}
          </span>
        </p>
      )}
    </div>
  );
}

function Folders({ roots }: { roots: readonly LibraryRoot[] }) {
  const { t } = useTranslation('local');
  const shows = useQuery(localShowsQuery);
  const remove = useRemoveLibraryRoot();
  const purge = usePurgeMissingFiles();
  const known = useLocalAvailabilityMap();
  const holding = useFocusAfter(() => document.querySelector('h1'));
  const missing = useMemo(
    () => [...known.values()].reduce((sum, { availability }) => sum + availability.missing_count, 0),
    [known],
  );
  const episodes = useMemo(() => shows.data?.reduce((sum, show) => sum + episodesHere(show), 0), [shows.data]);
  const bytes = roots.reduce((sum, root) => sum + root.bytes, 0);

  return (
    <div className="flex flex-col gap-3" {...holding}>
      <div className="flex min-h-9 flex-wrap items-center gap-x-4 gap-y-2 text-text-secondary controller:min-h-12">
        {shows.data && episodes !== undefined && (
          <p>
            <Facts
              facts={[
                t('show_count', { count: shows.data.length }),
                t('episode_count', { count: episodes }),
                byteSize(bytes),
              ]}
            />
          </p>
        )}
        {missing > 0 && (
          <Button
            variant="ghost"
            loading={purge.isPending}
            onClick={() =>
              purge.mutate(undefined, {
                onSuccess: (removed) =>
                  showToast({ level: 'success', message: t('missing_cleaned', { count: removed }) }),
              })
            }
          >
            {t('clean_missing', { count: missing })}
          </Button>
        )}
        <ScanLine />
      </div>
      <ul aria-label={t('roots.title')} className="grid grid-cols-1 gap-2 @sm:grid-cols-2 @lg:grid-cols-3">
        {roots.map((root) => (
          <li key={root.id} className="flex min-w-0 items-center gap-3 rounded-md bg-surface-2 py-2 ps-4 pe-2">
            <HardDrive className="shrink-0 text-text-muted" aria-hidden="true" />
            <div className="min-w-0 flex-1">
              <p className="truncate text-label" title={root.path}>
                {root.label}
              </p>
              <p className="text-caption text-text-secondary">
                <Facts
                  facts={[
                    byteSize(root.bytes),
                    t('file_count', { count: root.files }),
                    ...(root.enabled ? [] : [t('off')]),
                  ]}
                />
              </p>
            </div>
            <IconButton
              label={t('roots.remove_named', { name: root.label })}
              icon={<Trash2 />}
              onClick={(event) => {
                // It says itself why it failed.
                sendOff(event.currentTarget.closest('li'), () => remove.mutateAsync(root.id), { closes: false }).catch(
                  () => {},
                );
              }}
            />
          </li>
        ))}
      </ul>
    </div>
  );
}
