// SPDX-License-Identifier: GPL-3.0-or-later
// Which episodes of a show to download, and how (docs/02, Download dialog; docs/06).
import { keepPreviousData, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { TriangleAlert } from 'lucide-react';
import { useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link, useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { DownloadItem } from '../../api/bindings/DownloadItem';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { Mode } from '../../api/bindings/Mode';
import type { QualityPref } from '../../api/bindings/QualityPref';
import type { SubtitleHandling } from '../../api/bindings/SubtitleHandling';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useEngineStatus, useSettings } from '../../app/queries';
import { InstallCommand } from '../../components/InstallCommand';
import { OpenTools } from '../setup/OpenTools';
import { LoadError } from '../../components/LoadError';
import { useHeldError } from '../../components/useHeldError';
import { useFocusAfter } from '../../components/useHeldFocus';
import { Waiting } from '../../components/Waiting';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { Input } from '../../components/ui/Input';
import { RadioGroup } from '../../components/ui/RadioGroup';
import { Segmented } from '../../components/ui/Segmented';
import { Select } from '../../components/ui/Select';
import { Skeleton } from '../../components/ui/Skeleton';
import { showToast } from '../../components/ui/toasts';
import { nextUp } from '../show/nextUp';
import { rangeOf } from '../show/range';
import { catalogQuery, episodesKey, showKey } from '../show/show';
import { useShowStore } from '../show/store';
import { useShowActions } from '../show/useShowActions';
import { byteSize } from '../units';
import { useDownloadDialog, type Ask, type Choice } from './dialogStore';
import { BATCH, plan } from './plan';
import { downloadedFilesQuery, downloadsQuery } from './queries';
import { QUALITY_HEIGHTS, qualityName } from './words';

export function DownloadDialog() {
  const asked = useDownloadDialog((store) => store.asked);
  // Each asking is a form of its own, with nothing left of an earlier one.
  return asked ? <Asked key={asked.serial} asked={asked} /> : null;
}

// Written out, so that the check of the strings finds them.
const SUBTITLES = {
  embed: 'subtitle_choice.embed',
  sidecar: 'subtitle_choice.sidecar',
  none: 'subtitle_choice.none',
} as const;

function Asked({ asked }: { asked: Ask & { serial: number } }) {
  const { t, i18n } = useTranslation(['downloads', 'show', 'player', 'settings', 'common', 'errors']);
  const client = useQueryClient();
  const navigate = useNavigate();
  const open = useDownloadDialog((store) => store.open);
  const close = useDownloadDialog((store) => store.close);
  const form = useId();
  const qualityId = useId();
  const subtitlesId = useId();
  const settings = useSettings().data;
  const status = useEngineStatus();
  const scope = status.data?.mode_scope;
  const key = showKey(asked.show);
  const actions = useShowActions(asked.show);

  // A show without an AniList ID is given one before anything is asked about it.
  const identify = useQuery({
    queryKey: ['download_identify', asked.serial],
    queryFn: actions.identified,
    enabled: 'local' in asked.show,
    staleTime: Infinity,
    gcTime: 0,
  });
  const id: AnilistId | undefined = 'anilist' in asked.show ? asked.show.anilist : identify.data;
  const wanted = id === undefined ? undefined : { anilist: id };

  const [modeChosen, setMode] = useState<Mode | undefined>(() => useShowStore.getState().modes[key]);
  const mode = modeChosen ?? settings?.['playback.mode'] ?? 'sub';
  const [qualityChosen, setQuality] = useState<QualityPref>();
  const quality = qualityChosen ?? settings?.['downloads.quality'] ?? 'best';
  const [subtitlesChosen, setSubtitles] = useState<SubtitleHandling>();
  const subtitles = subtitlesChosen ?? settings?.['downloads.subtitles'] ?? 'embed';
  const [picked, setChoice] = useState<Choice>(asked.choice);
  const [from, setFrom] = useState<string>();
  const [to, setTo] = useState<string>();
  const [confirming, setConfirming] = useState(false);
  const dubMissing = useShowStore((store) => store.dubMissing[wanted ? showKey(wanted) : key]);

  const catalog = useQuery({ ...catalogQuery(wanted ?? asked.show), enabled: wanted !== undefined });
  const episodesAsked = episodesKey(wanted ?? asked.show, mode, scope);
  const episodes = useQuery({
    queryKey: episodesAsked,
    queryFn: () => commands.engine_episodes(wanted!, mode, { byUser: true }),
    enabled: wanted !== undefined && settings !== undefined && !status.isPending,
  });
  const files = useQuery({ ...downloadedFilesQuery(id), enabled: id !== undefined });
  const jobs = useQuery({
    ...downloadsQuery,
    select: (all) => all.jobs.filter((job) => job.anilist_id === id),
  });
  // A file that is marked missing may be back, and the host would refuse a second copy of it.
  const gone = files.data?.some((file) => file.missing) === true;
  const rescan = useQuery({
    queryKey: ['downloads_rescan', asked.serial],
    queryFn: async () => {
      await commands.downloads_rescan();
      await client.invalidateQueries({ queryKey: ['downloads_files'] });
      return true;
    },
    enabled: gone,
    staleTime: Infinity,
    gcTime: 0,
  });

  // A failure stays, with its Retry, while it is asked for again.
  const identifyError = useHeldError(identify);
  const catalogError = useHeldError(catalog);
  const episodesError = useHeldError(episodes, JSON.stringify(episodesAsked));
  const filesError = useHeldError(files);
  const jobsError = useHeldError(jobs);
  const inside = useRef<HTMLDivElement>(null);
  // The box with Retry goes once what it asked for is there: the choice has the focus then.
  const holding = useFocusAfter(() =>
    inside.current?.querySelector<HTMLElement>('[role="radio"][aria-checked="true"], button'),
  );

  const list = episodes.data;
  const saved = catalog.data?.episodes ?? [];
  const watched = new Set(saved.filter((one) => one.watched).map((one) => one.episode));
  const ready = list !== undefined && catalog.data !== undefined && files.data !== undefined && jobs.data !== undefined;
  const unwatched = list?.filter((episode) => !watched.has(episode)) ?? [];
  const next = asked.episode ?? (list && nextUp(list, saved)?.episode);
  const single = next !== undefined && list?.includes(next) ? next : undefined;
  const selected = asked.selected ?? [];
  const range = rangeOf(list ?? [], from ?? unwatched[0] ?? list?.[0] ?? '', to ?? list?.at(-1) ?? '');
  // One that does not fit the version that is chosen falls back to what is there.
  const choice = picked === 'episode' && single === undefined ? 'unwatched' : picked;
  const chosen: readonly EpisodeNumber[] = !list
    ? []
    : {
        episode: single === undefined ? [] : [single],
        selected: list.filter((episode) => selected.includes(episode)),
        range: range.episodes,
        all: list,
        unwatched,
      }[choice];
  const planned = plan(chosen, mode, files.data ?? [], jobs.data ?? []);
  const items: DownloadItem[] =
    id === undefined ? [] : planned.add.map((episode) => ({ anilist_id: id, episode, mode, quality, subtitles }));
  const counted = ready && !(gone && rescan.isPending);
  const estimate = useQuery({
    queryKey: ['downloads_estimate', items],
    queryFn: () => commands.downloads_estimate(items),
    enabled: counted,
    placeholderData: keepPreviousData,
    gcTime: 0,
  });
  const room = estimate.data;
  const missing = room?.tools_missing;
  const short = !estimate.isPlaceholderData && room?.fits === false && items.length > 0;
  // Without an estimate the host still looks before it starts a job.
  const waiting = !estimate.isError && (room === undefined || estimate.isPlaceholderData);
  const blocked = !counted || items.length === 0 || waiting || short || Boolean(missing);

  const count = (value: number) => ({ count: value });
  const names = (numbers: readonly string[]) => new Intl.ListFormat(i18n.language).format(numbers);

  const add = useMutation({
    mutationFn: () => commands.downloads_enqueue(items),
    onSuccess: ({ added, refused }) => {
      close();
      const lines = [t('dialog.added', count(added.length))];
      if (refused.length) lines.push(t('dialog.skipped', count(refused.length)));
      showToast({
        level: added.length ? 'success' : 'warning',
        message: lines.join(' '),
        action: { label: t('dialog.show'), onClick: () => void navigate('/downloads/queue') },
      });
    },
    onError: () => setConfirming(false),
  });

  const submit = () => {
    if (blocked || add.isPending) return;
    if (items.length > BATCH && !confirming) setConfirming(true);
    else add.mutate();
  };

  const size = room && !estimate.isPlaceholderData ? byteSize(room.needed_bytes) : undefined;
  const free = room?.free_bytes == null ? undefined : byteSize(room.free_bytes);
  // With a folder of its own for part files, the free space may be that drive's and not the downloads folder's.
  const folder = settings?.['downloads.temp_dir'] ? undefined : settings?.['downloads.folder'];
  // The host leaves this much of the drive alone, so "fits" is more than "needed is less than free".
  const kept = (settings?.['downloads.min_free_space'] ?? 0) * 1_000_000_000;

  // One sentence for all that is known of the choice, so that a translation can order it.
  const summary = () => {
    const given = { ...count(items.length), size, free, folder };
    if (size && free) return t(folder ? 'dialog.summary' : 'dialog.summary_unplaced', given);
    if (size) return t('dialog.summary_sized', given);
    if (!free) return t('dialog.count', given);
    return t(folder ? 'dialog.summary_free' : 'dialog.summary_free_unplaced', given);
  };

  let body;
  if (identifyError) {
    const failed = toIpcError(identifyError);
    const unmatched = failed.code === 'catalog.not_identified';
    body = (
      <LoadError
        onLeave={close}
        error={failed}
        busy={identify.isFetching}
        action={unmatched ? t('show:match_to_anilist') : undefined}
        onAction={() => {
          if (!unmatched) return void identify.refetch();
          close();
          actions.match();
        }}
      />
    );
  } else if (wanted && (catalogError || (episodesError && !list))) {
    const failed = toIpcError(catalogError ?? episodesError);
    body =
      failed.code === 'engine.no_episodes' ? (
        <p>{scope === 'all' && mode === 'dub' ? t('show:no_dub') : errorText(failed).body}</p>
      ) : (
        <LoadError
          onLeave={close}
          error={failed}
          busy={catalog.isFetching || episodes.isFetching}
          onAction={() => void (catalogError ? catalog.refetch() : episodes.refetch())}
        />
      );
  } else if ((filesError && !files.data) || (jobsError && !jobs.data)) {
    // Without them nothing can be left out of the count.
    body = (
      <LoadError
        onLeave={close}
        error={toIpcError(filesError ?? jobsError)}
        busy={files.isFetching || jobs.isFetching}
        onAction={() => {
          if (filesError) void files.refetch();
          if (jobsError) void jobs.refetch();
        }}
      />
    );
  } else if (!ready) {
    body = (
      <Waiting>
        {'local' in asked.show && identify.isPending && <p>{t('dialog.identifying')}</p>}
        {Array.from({ length: 4 }, (_, at) => (
          <Skeleton key={at} className="h-9 w-full" />
        ))}
      </Waiting>
    );
  }

  const choices = [
    single !== undefined && { value: 'episode' as const, label: t('dialog.episode', { episode: single }) },
    selected.length > 0 && { value: 'selected' as const, label: t('dialog.selected', count(selected.length)) },
    { value: 'range' as const, label: t('dialog.range') },
    { value: 'all' as const, label: t('dialog.all', count(list?.length ?? 0)) },
    { value: 'unwatched' as const, label: t('dialog.unwatched', count(unwatched.length)) },
  ].filter((one) => one !== false);
  const unknown = (number: string | undefined) =>
    number?.trim() ? t('show:jump_none', { number: number.trim() }) : undefined;
  const versions = (
    <Segmented
      label={t('show:version')}
      options={[
        { value: 'sub', label: t('show:sub') },
        { value: 'dub', label: t(dubMissing && scope !== 'all' ? 'show:dub_not_found' : 'show:dub') },
      ]}
      value={mode}
      onChange={setMode}
    />
  );
  // Those of the selection that this version does not list.
  const unlisted = choice === 'selected' && list ? selected.length - chosen.length : 0;

  const fields = !body && (
    <form
      id={form}
      className="flex flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      {missing && (
        <div className="flex flex-col gap-1">
          <p className="flex items-center gap-2">
            <TriangleAlert className="size-4 shrink-0 text-warning" />
            {errorText(missing).body}
          </p>
          {missing.params?.command !== undefined && (
            <InstallCommand command={String(missing.params.command)} family={missing.params.family} />
          )}
          <div className="empty:hidden">
            <OpenTools error={missing} onLeave={close} />
          </div>
        </div>
      )}
      <RadioGroup label={t('dialog.episodes')} stacked options={choices} value={choice} onChange={setChoice} />
      {choice === 'range' && (
        <div className="flex gap-3">
          <Input
            className="flex-1"
            label={t('player:range_play.from')}
            value={from ?? unwatched[0] ?? list?.[0] ?? ''}
            onValueChange={(value) => {
              setFrom(value);
            }}
            error={range.fromUnknown ? unknown(from) : undefined}
          />
          <Input
            className="flex-1"
            label={t('player:range_play.to')}
            value={to ?? list?.at(-1) ?? ''}
            onValueChange={(value) => {
              setTo(value);
            }}
            error={
              range.toUnknown
                ? unknown(to)
                : range.backwards
                  ? t('player:range_play.backwards', { number: (from ?? '').trim() })
                  : undefined
            }
          />
        </div>
      )}
      {versions}
      {dubMissing && scope !== 'all' && mode === 'dub' && <p className="text-caption">{t('dialog.dub_missing')}</p>}
      <div className="flex flex-wrap gap-x-6 gap-y-3">
        <div className="flex max-w-full flex-col gap-1">
          <label htmlFor={qualityId} className="text-label text-text-secondary">
            {t('settings:playback.quality.label')}
          </label>
          <Select
            id={qualityId}
            value={quality}
            onChange={setQuality}
            options={['best', ...QUALITY_HEIGHTS, 'worst'].map((value) => ({ value, label: qualityName(value) }))}
          />
        </div>
        <div className="flex max-w-full flex-col gap-1">
          <label htmlFor={subtitlesId} className="text-label text-text-secondary">
            {t('dialog.subtitles')}
          </label>
          <Select
            id={subtitlesId}
            value={subtitles}
            onChange={setSubtitles}
            options={(['embed', 'sidecar', 'none'] as const).map((value) => ({ value, label: t(SUBTITLES[value]) }))}
          />
        </div>
      </div>
    </form>
  );

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => !next && close()}
      title={t('dialog.title', { title: asked.title })}
      clampTitle
      busy={add.isPending}
      returnFocus={() => asked.returnFocus?.() ?? document.querySelector<HTMLElement>('h1')}
      actions={
        <>
          {/* Beside the buttons it acts on, where no scrolling takes it away. */}
          <div role="status" className="flex w-full flex-col gap-1 text-caption text-text-secondary">
            {!confirming && !body && counted && (
              <>
                {short ? (
                  <div className="flex items-start gap-2 text-body text-text">
                    <TriangleAlert className="mt-1 size-4 shrink-0 text-warning" />
                    <div className="min-w-0 wrap-anywhere">
                      <p>
                        {t(folder ? 'dialog.no_room' : 'dialog.no_room_unplaced', {
                          needed: size ?? '',
                          free: free ?? '',
                          folder,
                        })}
                      </p>
                      {kept > 0 && <p>{t('dialog.kept', { size: byteSize(kept) })}</p>}
                    </div>
                  </div>
                ) : (
                  items.length > 0 && <p className="text-body wrap-anywhere text-text">{summary()}</p>
                )}
                {short && (
                  <Link
                    to="/settings/downloads"
                    onClick={close}
                    className="self-start text-label text-accent underline"
                  >
                    {t('dialog.settings')}
                  </Link>
                )}
                {planned.downloaded.length > 0 && <p>{t('dialog.downloaded', count(planned.downloaded.length))}</p>}
                {planned.incomplete.length > 0 && (
                  <p>
                    {t('dialog.incomplete', {
                      count: planned.incomplete.length,
                      episodes: names(planned.incomplete),
                    })}
                  </p>
                )}
                {planned.again.length > 0 && (
                  <p>{t('dialog.incomplete_again', { count: planned.again.length, episodes: names(planned.again) })}</p>
                )}
                {planned.queued.length > 0 && <p>{t('dialog.queued', count(planned.queued.length))}</p>}
                {planned.failed.length > 0 && <p>{t('dialog.failed', count(planned.failed.length))}</p>}
                {unlisted > 0 && <p>{t('dialog.unlisted', count(unlisted))}</p>}
                {choice === 'unwatched' && list && list.length > 0 && unwatched.length === 0 && (
                  <p>{t('dialog.all_watched')}</p>
                )}
              </>
            )}
          </div>
          {add.isError && (
            <p role="alert" className="w-full text-danger">
              {errorText(toIpcError(add.error)).body}
            </p>
          )}
          {confirming ? (
            <>
              {/* The one that changes nothing has the focus. */}
              <Button key="back" autoFocus disabled={add.isPending} onClick={() => setConfirming(false)}>
                {t('dialog.back')}
              </Button>
              <Button key="go" variant="primary" loading={add.isPending} onClick={submit}>
                {t('dialog.download', count(items.length))}
              </Button>
            </>
          ) : (
            <>
              <DialogClose render={<Button disabled={add.isPending} />}>{t('common:cancel')}</DialogClose>
              <Button
                key="download"
                variant="primary"
                type="submit"
                form={form}
                disabled={blocked || Boolean(body)}
                loading={add.isPending}
              >
                {items.length === 0
                  ? t('dialog.download_none')
                  : t(items.length > BATCH ? 'dialog.download_many' : 'dialog.download', count(items.length))}
              </Button>
            </>
          )}
        </>
      }
    >
      <div ref={inside} className="flex flex-col gap-4" {...holding}>
        {confirming ? (
          <p>
            {t('dialog.confirm', count(items.length))} {size && t('dialog.confirm_size', { size })}
          </p>
        ) : (
          (body ?? fields)
        )}
        {/* The other version may have a list where this one has none. */}
        {episodesError && !list && versions}
      </div>
    </Dialog>
  );
}
