// SPDX-License-Identifier: GPL-3.0-or-later
// The cards, the rows and grids they stand in, and what a card holds back.
import { HardDrive } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import { Billboard, BillboardSkeleton } from '../../components/Billboard';
import { EpisodeRow } from '../../components/EpisodeRow';
import { LandscapeCard, LandscapeCardSkeleton } from '../../components/LandscapeCard';
import { PagedRail } from '../../components/PagedRail';
import { PosterCard } from '../../components/PosterCard';
import { PreviewCard } from '../../components/PreviewCard';
import { QuickView } from '../../components/QuickView';
import { RankCard } from '../../components/RankCard';
import { Button } from '../../components/ui/Button';
import { hasPreviews } from '../../components/ui/previewStore';
import { showToast } from '../../components/ui/toasts';
import { VirtualRows } from '../../components/VirtualRows';
import { WatchlistButton } from '../../components/WatchlistButton';
import { CardMenu } from '../../features/home/CardMenu';
import art from './art.svg';
import type { DATA } from './data';
import wide from './wide.svg';

type Data = (typeof DATA)[keyof typeof DATA];

const STATUSES = ['watching', 'planning', 'completed', 'paused', 'dropped'] as const;
const MANY = Array.from({ length: 24 }, (_, at) => at);
const FEW = MANY.slice(0, 2);
const ONE = MANY.slice(0, 1);
/** A show of which nothing is known but the shortest name, with a picture nobody has. */
const BARE = { title: 'K', gone: { src: '/gone.webp' } };
/** More pages than a row has marks for. */
const LONG = Array.from({ length: 1000 }, (_, at) => at);
const TOP = MANY.slice(0, 10);
/** Its first card has a wide picture, the second a poster, the third neither, the fourth no facts yet. */
const KIND = ['wide', 'poster', 'bare', 'waiting'] as const;
const kindOf = (at: number) => KIND[at % KIND.length]!;
/** A show that no data is kept of, so that saving in the real app changes nothing. */
const NOBODY = 0;

const poster = { src: art };
const banner = { src: wide };

function pictures(at: number) {
  const kind = kindOf(at);
  return { banner: kind === 'wide' ? banner : undefined, poster: kind === 'bare' ? undefined : poster };
}

/** The quick view of one of the cards, in one of its states. */
function useQuickView(data: Data) {
  const { t } = useTranslation(['show', 'common']);
  const [at, setAt] = useState<number>();
  // Kept while the dialog fades out.
  const [shown, setShown] = useState(0);
  const [status, setStatus] = useState<LibraryStatus | null>('watching');
  const kind = kindOf(shown);
  const known = kind !== 'waiting';
  const dialog = (
    <QuickView
      open={at !== undefined}
      onOpenChange={() => setAt(undefined)}
      title={data.title}
      {...pictures(shown)}
      facts={known ? data.showFacts : undefined}
      genres={known ? data.genres : undefined}
      synopsis={known ? data.synopsis : undefined}
      failed={
        shown === KIND.length * 2 - 1
          ? {
              error: { code: 'catalog.network', params: {}, retryable: true, detail: null },
              onRetry: () => setAt(undefined),
            }
          : undefined
      }
      play={kind === 'bare' ? undefined : { label: data.label, onClick: () => setAt(undefined) }}
      list={
        <WatchlistButton
          title={data.title}
          entry={status && { status }}
          onStatus={setStatus}
          onRemove={() => setStatus(null)}
        />
      }
      episodes={
        kind === 'bare'
          ? undefined
          : {
              said: t('episode_count', { count: 12 }),
              rows: ['1', '2', '3'].map((number) => (
                <EpisodeRow key={number} number={number} title={data.episodeTitle} thumbnail={banner} />
              )),
            }
      }
      onOpenPage={() => setAt(undefined)}
    />
  );
  return {
    dialog,
    open: (one: number) => {
      setShown(one);
      setAt(one);
    },
  };
}

/** Its first show has a wide picture, the second a poster, the third neither. */
function Boards({ data, onMore }: { data: Data; onMore: () => void }) {
  const [at, setAt] = useState(0);
  const [status, setStatus] = useState<LibraryStatus | null>(null);
  const kind = kindOf(at);
  return (
    <div className="w-full overflow-hidden p-8 [--page-padding:--spacing(8)] [--page-top:--spacing(8)]">
      <Billboard
        title={kind === 'bare' ? BARE.title : data.title}
        {...pictures(at)}
        color="#2f4858"
        facts={kind === 'bare' ? [] : [data.left, ...data.showFacts, data.onDisk]}
        synopsis={kind === 'bare' ? undefined : data.synopsis}
        action={{
          label: data.label,
          plays: kind !== 'bare',
          onClick: () => showToast({ level: 'info', message: data.label }),
        }}
        onMore={onMore}
        list={
          <WatchlistButton
            title={data.title}
            entry={status && { status }}
            onStatus={setStatus}
            onRemove={() => setStatus(null)}
          />
        }
        shows={[data.title, data.short, BARE.title]}
        at={at}
        onTurn={setAt}
      />
    </div>
  );
}

export function Cards({ data, section }: { data: Data; section: (name: string, children: ReactNode) => ReactNode }) {
  const [statuses, setStatuses] = useState<Partial<Record<number, LibraryStatus>>>({ 0: 'watching', 2: 'completed' });
  const quickView = useQuickView(data);
  const said = (words: string) => showToast({ level: 'info', message: words });
  const open = (at: number) => (hasPreviews() ? said(data.title) : quickView.open(at));

  const parts = {
    keyOf: String,
    menu: (at: number) => (
      <CardMenu show={NOBODY} episode={data.number} onPlay={() => said(data.label)} onMore={() => quickView.open(at)} />
    ),
    preview: (at: number) => (
      <PreviewCard
        title={data.title}
        {...pictures(at)}
        color="#2f4858"
        facts={kindOf(at) === 'waiting' ? undefined : data.showFacts}
        genres={kindOf(at) === 'waiting' ? undefined : data.genres}
        onDisk={kindOf(at) === 'bare' ? undefined : data.onDisk}
        synopsis={kindOf(at) === 'waiting' ? undefined : data.synopsis}
        play={kindOf(at) === 'bare' ? undefined : { label: data.label, onClick: () => said(data.label) }}
        status={statuses[at] ?? null}
        onStatus={(status) => setStatuses((before) => ({ ...before, [at]: status }))}
        onMore={() => quickView.open(at)}
        onOpen={() => open(at)}
      />
    ),
    onQuickView: quickView.open,
  };
  const card = (at: number) => ({
    title: data.title,
    facts: [data.fresh],
    score: data.score,
    status: statuses[at],
    image: kindOf(at) === 'bare' ? undefined : poster,
    badge: at % 3 === 0 ? { icon: <HardDrive className="size-4" />, label: data.badge } : undefined,
    onClick: () => open(at),
  });

  return (
    <>
      {section(
        'Poster card with a list mark and a score',
        STATUSES.map((status) => (
          <PosterCard
            key={status}
            title={data.title}
            facts={data.facts}
            score={data.score}
            status={status}
            image={poster}
            badge={{ icon: <HardDrive className="size-4" />, label: data.badge }}
          />
        )),
      )}
      {section(
        'Landscape card',
        <>
          {[
            <LandscapeCard
              key="whole"
              title={data.title}
              number={data.number}
              episode={data.episode}
              left={data.left}
              image={banner}
              progress={0.6}
            />,
            <LandscapeCard key="bare" title={data.title} number={data.number} episode={data.episode} />,
            <LandscapeCardSkeleton key="loading" />,
          ].map((one) => (
            <div key={one.key} className="w-80">
              {one}
            </div>
          ))}
        </>,
      )}
      {section(
        'Billboard',
        <>
          <Boards data={data} onMore={() => quickView.open(0)} />
          <div className="w-full">
            <BillboardSkeleton />
          </div>
        </>,
      )}
      {section(
        'Quick view',
        ['wide picture', 'poster', 'nothing to play', 'loading', 'failed'].map((name, at) => (
          <Button key={name} onClick={() => quickView.open(at === 4 ? KIND.length * 2 - 1 : at)}>
            {name}
          </Button>
        )),
      )}
      {section(
        'Paged rail',
        <div className="flex w-full min-w-0 flex-col gap-(--rail-gap)">
          <PagedRail id="gallery-posters" title={data.title} to="/dev/gallery" items={MANY} {...parts}>
            {(at) => <PosterCard {...card(at)} />}
          </PagedRail>
          <PagedRail id="gallery-landscape" kind="landscape" title={data.short} items={MANY} {...parts}>
            {(at) => (
              <LandscapeCard
                title={data.title}
                number={data.number}
                episode={data.episode}
                left={data.left}
                image={kindOf(at) === 'bare' ? undefined : banner}
                progress={0.6}
                onClick={() => open(at)}
              />
            )}
          </PagedRail>
          <PagedRail id="gallery-rank" kind="rank" title={data.short} items={TOP} {...parts}>
            {(at) => <RankCard {...card(at)} rank={at + 1} />}
          </PagedRail>
          <PagedRail id="gallery-few" title={data.short} items={FEW} {...parts}>
            {(at) => <PosterCard {...card(at)} />}
          </PagedRail>
          <PagedRail id="gallery-long" title={data.short} items={LONG} {...parts}>
            {(at) => <PosterCard {...card(at)} />}
          </PagedRail>
          <PagedRail
            id="gallery-one"
            title={BARE.title}
            items={ONE}
            keyOf={String}
            preview={() => (
              <PreviewCard
                title={BARE.title}
                banner={BARE.gone}
                facts={[]}
                synopsis={null}
                status={null}
                onStatus={() => said(BARE.title)}
                onMore={() => quickView.open(2)}
                onOpen={() => open(2)}
              />
            )}
            onQuickView={quickView.open}
          >
            {() => <PosterCard title={BARE.title} image={BARE.gone} onClick={() => open(2)} />}
          </PagedRail>
          {(['poster', 'landscape', 'rank'] as const).map((kind) => (
            <PagedRail
              key={kind}
              id={`gallery-loading-${kind}`}
              kind={kind}
              title={data.short}
              items={undefined as number[] | undefined}
              keyOf={String}
            >
              {() => null}
            </PagedRail>
          ))}
          <PagedRail id="gallery-none" title={data.short} items={[]} keyOf={String} empty={data.sentence}>
            {() => null}
          </PagedRail>
        </div>,
      )}
      {section(
        'Grid of cards',
        <div className="w-full min-w-0">
          <VirtualRows label={data.short} items={MANY} rowHeight={270} gap={16} cards="poster" {...parts}>
            {(at) => <PosterCard {...card(at)} />}
          </VirtualRows>
        </div>,
      )}
      {quickView.dialog}
    </>
  );
}
