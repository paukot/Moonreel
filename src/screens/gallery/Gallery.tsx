// SPDX-License-Identifier: GPL-3.0-or-later
// Every primitive and composed component in its states, for review against DESIGN.md.
// Development builds only. Hover, press and focus are seen by using them.
import i18next from 'i18next';
import { EllipsisVertical, Info, Play, Plus, Search, Trash2 } from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import { catalogFixture, homeShowFixture } from '../../api/mocks/catalog';
import { libraryEntry } from '../../api/mocks/library';
import { EpisodeRow } from '../../components/EpisodeRow';
import { LoadError } from '../../components/LoadError';
import { ResumePrompt } from '../../components/ResumePrompt';
import { PosterCard, PosterCardSkeleton } from '../../components/PosterCard';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Avatar } from '../../components/ui/Avatar';
import { Badge } from '../../components/ui/Badge';
import { Banner } from '../../components/ui/Banner';
import { Button } from '../../components/ui/Button';
import { Checkbox } from '../../components/ui/Checkbox';
import { ChipGroup, RemovableChip } from '../../components/ui/Chip';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { Drawer } from '../../components/ui/Drawer';
import { EmptyState } from '../../components/ui/EmptyState';
import { IconButton } from '../../components/ui/IconButton';
import { Input } from '../../components/ui/Input';
import { Menu, MenuItem, MenuLink, MenuRadioGroup, MenuRadioItem } from '../../components/ui/Menu';
import { Pagination } from '../../components/ui/Pagination';
import { Popover } from '../../components/ui/Popover';
import { ProgressBar } from '../../components/ui/ProgressBar';
import { RadioGroup } from '../../components/ui/RadioGroup';
import { Skeleton } from '../../components/ui/Skeleton';
import { RangeSlider, Slider } from '../../components/ui/Slider';
import { Palette } from '../../components/ui/Palette';
import { Segmented } from '../../components/ui/Segmented';
import { Select } from '../../components/ui/Select';
import { StatBar } from '../../components/ui/StatBar';
import { Switch } from '../../components/ui/Switch';
import { SettingGroup } from '../../components/SettingGroup';
import { SettingRow } from '../../components/SettingRow';
import { Spinner } from '../../components/ui/Spinner';
import { Tabs } from '../../components/ui/Tabs';
import { showToast } from '../../components/ui/toasts';
import { Tooltip } from '../../components/ui/Tooltip';
import { ListRow } from '../../components/ui/ListRow';
import { WhatsNew } from '../../components/WhatsNew';
import { WatchlistButton } from '../../components/WatchlistButton';
import { WrongShowDialog } from '../../components/WrongShowDialog';
import art from './art.svg';
import { Cards } from './Cards';
import { DATA } from './data';
import { PlayerBars } from './PlayerBars';
import { ListEditor } from '../../features/library/ListEditor';
import { RESULT } from '../../features/search/result';
import { useRootAttribute } from './useRootAttribute';

/** A show that no data is kept of, so that saving in the real app changes nothing. */
const NOBODY = { anilist: 0 };

/** The list editor on a made-up entry. */
function ListEntry({ title }: { title: string }) {
  const { t } = useTranslation('library');
  const [open, setOpen] = useState(false);
  const [openings, setOpenings] = useState(0);
  return (
    <>
      <Button
        onClick={() => {
          setOpenings((made) => made + 1);
          setOpen(true);
        }}
      >
        {t('editor.title')}
      </Button>
      <ListEditor
        key={openings}
        edited={{
          show: homeShowFixture(31),
          entry: libraryEntry('watching', 7, {
            score: 75,
            started_on: '2026-09-30',
            rewatches: 1,
            notes: title,
            collections: [title],
          }),
          advanced_scores: { Story: 80, Music: 72.5 },
        }}
        open={open}
        onOpenChange={setOpen}
        onRemove={() => setOpen(false)}
      />
    </>
  );
}

/** "Wrong show?" on a fixture: its searches ask what answers the app. */
function WrongShow() {
  const { t } = useTranslation('show');
  const [open, setOpen] = useState(false);
  const [openings, setOpenings] = useState(0);
  const opener = useRef<HTMLButtonElement>(null);
  return (
    <>
      <Button
        ref={opener}
        onClick={() => {
          setOpenings((made) => made + 1);
          setOpen(true);
        }}
      >
        {t('wrong_show.menu')}
      </Button>
      <WrongShowDialog
        key={openings}
        open={open}
        onClose={() => setOpen(false)}
        show={NOBODY}
        catalog={{ ...catalogFixture({ anilist: 1 }), anilist_id: NOBODY.anilist }}
        returnFocus={() => opener.current}
      />
    </>
  );
}

const GALLERY = 'Gallery';
const VARIANTS = ['primary', 'secondary', 'ghost', 'danger'] as const;
const LEVELS = ['info', 'success', 'warning', 'danger'] as const;
const CHIPS = ['one', 'two', 'three', 'four', 'five'];

function Section({ name, children }: { name: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-title">{name}</h2>
      <div className="flex flex-wrap items-start gap-4">{children}</div>
    </section>
  );
}

function Choice<T extends string>({
  name,
  values,
  value,
  onChange,
}: {
  name: string;
  values: readonly T[];
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <div role="group" aria-label={name} className="flex gap-1">
      {values.map((option) => (
        <Button
          key={option}
          variant={option === value ? 'secondary' : 'ghost'}
          aria-pressed={option === value}
          onClick={() => onChange(option)}
        >
          {option}
        </Button>
      ))}
    </div>
  );
}

export function Gallery() {
  // Nothing until one is chosen here: the app's own theme stands.
  const [theme, setTheme] = useState<'dark' | 'light'>();
  const [size, setSize] = useState<'pointer' | 'controller'>('pointer');
  // en-XA shows text only after `npm run i18n:pseudo`.
  const [language, setLanguage] = useState<'en' | 'en-XA'>('en');
  const [set, setSet] = useState<keyof typeof DATA>('demo');
  const [quality, setQuality] = useState('1080p');
  const [flag, setFlag] = useState(true);
  const [ticked, setTicked] = useState(true);
  const [volume, setVolume] = useState(40);
  const [asked, setAsked] = useState(false);
  const [status, setStatus] = useState<LibraryStatus | undefined>('watching');
  const [tab, setTab] = useState('one');
  const [page, setPage] = useState(6);
  const [typed, setTyped] = useState('');
  const [palette, setPalette] = useState(false);
  const [stretch, setStretch] = useState<[number, number]>([20, 60]);
  const [chips, setChips] = useState(['one', 'three']);
  const [chip, setChip] = useState<string[]>([]);
  const data = DATA[set];
  const chipOptions = CHIPS.map((value, at) => ({
    value,
    label: [data.short, data.badge, data.label][at % 3]!,
    disabled: value === 'five',
  }));

  useRootAttribute('theme', theme);
  useRootAttribute('input', size === 'controller' ? 'controller' : undefined);
  useEffect(() => {
    const before = i18next.language;
    void i18next.changeLanguage(language);
    return () => void i18next.changeLanguage(before);
  }, [language]);

  return (
    <div className="flex flex-col gap-8">
      <ScreenHeading>{GALLERY}</ScreenHeading>
      <div className="flex flex-wrap gap-4">
        <Choice
          name="Theme"
          values={['dark', 'light']}
          value={theme ?? (document.documentElement.dataset.theme === 'light' ? 'light' : 'dark')}
          onChange={setTheme}
        />
        <Choice name="Size" values={['pointer', 'controller']} value={size} onChange={setSize} />
        <Choice name="Language" values={['en', 'en-XA']} value={language} onChange={setLanguage} />
        <Choice name="Data" values={['demo', 'worst']} value={set} onChange={setSet} />
      </div>

      {(['md', 'lg'] as const).map((buttonSize) => (
        <Section key={buttonSize} name={`Button ${buttonSize}`}>
          {VARIANTS.map((variant) => (
            <Button key={variant} variant={variant} size={buttonSize} icon={<Play />}>
              {data.short}
            </Button>
          ))}
          {VARIANTS.map((variant) => (
            <Button key={variant} variant={variant} size={buttonSize} disabled>
              {data.short}
            </Button>
          ))}
          {VARIANTS.map((variant) => (
            <Button key={variant} variant={variant} size={buttonSize} loading>
              {data.short}
            </Button>
          ))}
          <Button variant="primary" size={buttonSize}>
            {data.label}
          </Button>
        </Section>
      ))}

      <Section name="Icon button">
        <IconButton label={data.short} icon={<Plus />} />
        <IconButton label={data.short} icon={<Plus />} disabled />
        <IconButton label={data.short} icon={<Plus />} loading />
        <div className="flex gap-2 rounded-sm bg-video p-3">
          <IconButton label={data.short} icon={<Play />} variant="on-video" />
          <IconButton label={data.short} icon={<Play />} variant="on-video" loading />
        </div>
      </Section>

      <Section name="Input">
        <Input label={data.short} placeholder={data.title} className="w-64" />
        <Input label={data.short} defaultValue={data.title} icon={<Info />} className="w-64" />
        <Input label={data.short} defaultValue={data.title} error={data.sentence} className="w-64" />
        <Input label={data.short} defaultValue={data.title} disabled className="w-64" />
      </Section>

      <Section name="Switch">
        <Switch aria-labelledby="gallery-switch" checked={flag} onChange={setFlag} />
        <Switch aria-labelledby="gallery-switch" checked={!flag} onChange={(next) => setFlag(!next)} />
        <Switch aria-labelledby="gallery-switch" checked={false} onChange={setFlag} disabled />
        <Switch aria-labelledby="gallery-switch" checked onChange={setFlag} disabled />
        <span id="gallery-switch">{data.short}</span>
      </Section>

      <Section name="Select">
        <Select
          aria-labelledby="gallery-switch"
          value={quality}
          options={[
            { value: '1080p', label: data.title },
            { value: '720p', label: data.short },
            { value: '360p', label: data.label, disabled: true },
          ]}
          onChange={setQuality}
        />
        <Select
          aria-labelledby="gallery-switch"
          value="one"
          options={[{ value: 'one', label: data.title }]}
          onChange={() => {}}
          disabled
        />
      </Section>

      <Section name="Setting group">
        <div className="w-full max-w-192">
          <SettingGroup title={data.short} note={data.sentence}>
            <SettingRow label={data.title} help={data.sentence}>
              {(tied) => <Switch {...tied} checked={flag} onChange={setFlag} />}
            </SettingRow>
            <SettingRow label={data.short} help={data.sentence} error={data.sentence}>
              {(tied) => <Switch {...tied} checked={flag} onChange={setFlag} />}
            </SettingRow>
            <SettingRow label={data.label} help={data.sentence} stacked>
              {(tied) => <Input id={tied.id} label={data.label} hideLabel defaultValue={data.title} />}
            </SettingRow>
          </SettingGroup>
        </div>
      </Section>

      <Section name="Dialog">
        <Dialog
          title={data.title}
          trigger={<Button>{data.short}</Button>}
          actions={
            <>
              <DialogClose render={<Button variant="ghost">{data.short}</Button>} />
              <DialogClose render={<Button variant="primary">{data.label}</Button>} />
            </>
          }
        >
          {data.sentence}
        </Dialog>
        <Dialog
          title={data.title}
          trigger={<Button variant="danger">{data.short}</Button>}
          actions={<DialogClose render={<Button variant="danger">{data.label}</Button>} />}
        >
          {Array.from({ length: 30 }, (_, line) => (
            <p key={line}>{data.sentence}</p>
          ))}
        </Dialog>
      </Section>

      <Section name="Drawer">
        <Drawer
          title={data.label}
          trigger={<Button>{data.short}</Button>}
          actions={<Button onClick={() => setChips([])}>{data.short}</Button>}
        >
          <ChipGroup label={data.short} options={chipOptions} value={chips} onChange={setChips} multiple />
          <Checkbox label={data.label} checked={ticked} onChange={setTicked} />
          <Input label={data.short} defaultValue={data.title} />
          <ChipGroup label={data.title} options={chipOptions} value={chip} onChange={setChip} />
        </Drawer>
      </Section>

      <Section name="Chip">
        <ChipGroup label={data.short} options={chipOptions} value={chip} onChange={setChip} />
        <ChipGroup label={data.label} options={chipOptions} value={chips} onChange={setChips} multiple />
        {chips.map((value) => (
          <RemovableChip
            key={value}
            removeLabel={`Remove ${value}`}
            onRemove={() => setChips(chips.filter((other) => other !== value))}
          >
            {value === 'one' ? data.title : data.badge}
          </RemovableChip>
        ))}
      </Section>

      <Section name="Avatar">
        {(['sm', 'md', 'lg'] as const).map((avatarSize) => (
          <div key={avatarSize} className="flex items-center gap-3">
            <Avatar size={avatarSize} name={data.title} image={art} />
            <Avatar size={avatarSize} name={data.badge} />
            <Avatar size={avatarSize} />
          </div>
        ))}
      </Section>

      <Section name="Stat bar">
        <div className="flex w-full max-w-112 flex-col gap-3">
          <StatBar label={data.badge} value={1204} max={1204} text={data.facts} />
          <StatBar label={data.title} value={460} max={1204} text="460" mark={data.short} />
          <StatBar label={data.short} value={3} max={1204} text="3" />
          <StatBar label={data.short} value={0} max={0} text="0" />
        </div>
      </Section>

      <Section name="Menu">
        <Menu trigger={<Button>{data.short}</Button>}>
          <MenuItem icon={<Play />}>{data.label}</MenuItem>
          <MenuItem icon={<Trash2 />} disabled>
            {data.short}
          </MenuItem>
          <MenuRadioGroup value={quality} onValueChange={setQuality}>
            <MenuRadioItem value="1080p">{data.title}</MenuRadioItem>
            <MenuRadioItem value="720p">{data.short}</MenuRadioItem>
          </MenuRadioGroup>
          <MenuLink render={<Link to="/dev/gallery" />} icon={<Info />} current>
            {data.label}
          </MenuLink>
          <MenuLink render={<Link to="/" />} icon={<Info />}>
            {data.short}
          </MenuLink>
        </Menu>
      </Section>

      <Section name="Context menu">
        <ContextMenu
          menu={
            <>
              <MenuItem icon={<Play />}>{data.label}</MenuItem>
              <MenuItem icon={<Trash2 />} disabled>
                {data.short}
              </MenuItem>
            </>
          }
        >
          <Button>{data.title}</Button>
        </ContextMenu>
      </Section>

      <Section name="Checkbox, radio, slider, popover">
        <Checkbox label={data.short} checked={ticked} onChange={setTicked} />
        <Checkbox label={data.label} checked={false} onChange={() => {}} disabled />
        <RadioGroup
          label={data.short}
          options={[
            { value: '1080p', label: data.short },
            { value: '720p', label: data.badge },
          ]}
          value={quality as '1080p' | '720p'}
          onChange={setQuality}
        />
        <RadioGroup
          stacked
          label={data.short}
          options={[
            { value: 'one', label: data.title },
            { value: 'two', label: data.sentence, disabled: true },
          ]}
          value={tab === 'one' ? 'one' : null}
          onChange={setTab}
        />
        <Slider label={data.short} value={volume} max={100} onCommit={setVolume} className="w-60" />
        <div className="w-60">
          <RangeSlider
            label={data.short}
            thumbs={[data.badge, data.title]}
            value={stretch}
            min={0}
            max={100}
            text={(from, to) => `${from}–${to}`}
            onCommit={(from, to) => setStretch([from, to])}
          />
        </div>
        <Popover label={data.short} trigger={<Button>{data.short}</Button>}>
          <Checkbox label={data.title} checked={ticked} onChange={setTicked} />
          <p>{data.sentence}</p>
        </Popover>
      </Section>

      <Section name="Pagination">
        <Pagination label={data.short} page={page} pages={12} onPage={setPage} />
        <Pagination label={data.badge} page={Math.min(page, 3)} pages={3} onPage={setPage} />
      </Section>

      <Section name="Load error, resume prompt">
        <LoadError error={{ code: 'catalog.network', retryable: true }} onAction={() => {}} />
        <LoadError error={{ code: 'catalog.unheard_of', retryable: false }} action={data.label} onAction={() => {}} />
        <Button onClick={() => setAsked(true)}>{data.short}</Button>
        {asked && (
          <ResumePrompt
            title={data.title}
            episode={data.number}
            position={724}
            onResume={() => setAsked(false)}
            onStartOver={() => setAsked(false)}
            onCancel={() => setAsked(false)}
          />
        )}
      </Section>

      <Section name="Now-playing bar">
        <PlayerBars data={data} />
      </Section>

      <Section name="Toast">
        {LEVELS.map((level) => (
          <Button key={level} onClick={() => showToast({ level, message: data.sentence })}>
            {level}
          </Button>
        ))}
        <Button
          onClick={() =>
            showToast({
              level: 'info',
              title: data.title,
              message: data.sentence,
              action: { label: data.short, onClick: () => {} },
            })
          }
        >
          {data.label}
        </Button>
      </Section>

      <Section name="Banner">
        <div className="flex w-full flex-col gap-2">
          <Banner level="info" action={<Button variant="primary">{data.short}</Button>} onDismiss={() => {}}>
            {data.sentence}
          </Banner>
          <Banner level="warning" action={<Button variant="primary">{data.short}</Button>}>
            {data.sentence}
          </Banner>
          <Banner level="blocking">{data.sentence}</Banner>
        </div>
      </Section>

      <Section name="Tooltip, badge, progress, spinner, skeleton">
        <Tooltip label={data.sentence}>
          <Button>{data.short}</Button>
        </Tooltip>
        <Badge icon={<Info className="size-4" />}>{data.badge}</Badge>
        <ProgressBar value={0.4} label={data.short} className="w-40" />
        <Spinner />
        <Skeleton className="h-9 w-40" />
      </Section>

      <Section name="Empty state">
        <div className="w-80">
          <EmptyState size="sm" message={data.sentence} action={<Button variant="primary">{data.label}</Button>} />
        </div>
        <div className="w-80">
          <EmptyState message={data.sentence} action={<Button variant="primary">{data.short}</Button>} />
        </div>
      </Section>

      <Section name="Poster card">
        <PosterCard title={data.title} facts={data.facts} image={{ src: art }} />
        <PosterCard title={data.title} facts={data.facts} image={{ src: art }} progress={0.6} />
        <PosterCard
          title={data.title}
          image={{ src: art }}
          badge={{ icon: <Info className="size-4" />, label: data.badge }}
        />
        <PosterCard
          title={data.title}
          image={{ src: art }}
          badge={{
            icon: <Info className="size-4" />,
            label: data.badge,
            action: { name: data.label, onClick: () => {} },
          }}
        />
        <PosterCard title={data.title} facts={data.facts} />
        <PosterCardSkeleton />
      </Section>

      <Cards data={data} section={(name, children) => <Section name={name}>{children}</Section>} />

      <Section name="Wrong show dialog">
        <WrongShow />
      </Section>

      <Section name="Episode row">
        <div className="w-full max-w-192">
          <EpisodeRow number={data.number} title={data.episodeTitle} />
          <EpisodeRow number={data.number} title={data.episodeTitle} watched />
          <EpisodeRow number={data.number} title={data.episodeTitle} facts={[data.episodeFacts]} progress={0.5} />
          <EpisodeRow number={data.number} />
          <EpisodeRow
            number={data.number}
            title={data.episodeTitle}
            actions={<IconButton label={data.label} icon={<EllipsisVertical />} />}
          />
          <EpisodeRow
            number={data.number}
            title={data.episodeTitle}
            selected={ticked}
            onClick={() => setTicked(!ticked)}
          />
          <EpisodeRow number={data.number} selected={false} />
          <EpisodeRow
            roomy
            framed
            number={data.number}
            title={data.episodeTitle}
            synopsis={data.synopsis}
            facts={[data.episodeFacts]}
            length={data.episodeFacts}
            progress={0.5}
          />
          <EpisodeRow roomy framed absent number={data.number} title={data.episodeTitle} />
        </div>
      </Section>

      <Section name="Watchlist button">
        <WatchlistButton title={data.title} entry={null} onStatus={setStatus} onRemove={() => setStatus(undefined)} />
        <WatchlistButton
          title={data.title}
          entry={status ? { status } : null}
          onStatus={setStatus}
          onRemove={() => setStatus(undefined)}
        />
      </Section>

      <Section name="Tabs">
        <Tabs
          label={data.short}
          tabs={[
            { value: 'one', label: data.short },
            { value: 'two', label: data.label },
            { value: 'three', label: data.badge },
          ]}
          value={tab}
          onChange={setTab}
        >
          <p>{data.sentence}</p>
        </Tabs>
        <Tabs
          label={data.title}
          variant="segment"
          tabs={[
            { value: 'one', label: data.short },
            { value: 'two', label: data.label },
          ]}
          value={tab}
          onChange={setTab}
        >
          <p>{data.sentence}</p>
        </Tabs>
        <Segmented
          label={data.short}
          options={[
            { value: '1080p', label: data.short },
            { value: '720p', label: data.badge },
          ]}
          value={quality as '1080p' | '720p'}
          onChange={setQuality}
        />
      </Section>

      <Section name="List row">
        <div className="flex w-full flex-col">
          <ListRow onClick={() => {}} actions={<IconButton label={data.label} icon={<EllipsisVertical />} />}>
            {data.title}
          </ListRow>
          <ListRow onClick={() => {}} second={data.sentence}>
            {data.title}
          </ListRow>
          <ListRow onClick={() => {}} second={data.sentence} selected>
            {data.title}
          </ListRow>
        </div>
      </Section>

      <Section name="Score and dates dialog">
        <ListEntry title={data.title} />
      </Section>

      <Section name="What's new">
        <WhatsNew
          entries={Array.from({ length: set === 'worst' ? 40 : 2 }, (_, at) => ({
            version: `0.${40 - at}.0`,
            date: '2027-03-01',
            intro: [data.sentence],
            sections: [{ kind: 'new' as const, points: [data.label, data.episodeTitle] }],
          }))}
        />
      </Section>

      <Section name="Palette">
        <Button onClick={() => setPalette(true)}>{data.short}</Button>
        <Palette
          open={palette}
          onOpenChange={setPalette}
          title={data.short}
          field={
            <Input
              label={data.short}
              hideLabel
              icon={<Search />}
              placeholder={data.short}
              value={typed}
              onValueChange={setTyped}
            />
          }
        >
          {[data.title, data.episodeTitle, data.short].map((words) => (
            <button key={words} type="button" data-result="" onClick={() => setPalette(false)} className={RESULT}>
              {words}
            </button>
          ))}
        </Palette>
      </Section>
    </div>
  );
}
