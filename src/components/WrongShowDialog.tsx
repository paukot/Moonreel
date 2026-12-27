// SPDX-License-Identifier: GPL-3.0-or-later
// "Wrong show?" (docs/02): what the source calls the show, what it was matched to, and the two
// ways to set that right. Each opening is a dialog of its own, so it is mounted by a new key.
import { useQuery } from '@tanstack/react-query';
import { useRef, useState, type SubmitEvent } from 'react';
import { Trans, useTranslation } from 'react-i18next';
import type { CatalogShow } from '../api/bindings/CatalogShow';
import type { Rematch } from '../api/bindings/Rematch';
import type { ShowInfo } from '../api/bindings/ShowInfo';
import type { WantedShow } from '../api/bindings/WantedShow';
import { commands } from '../api/commands';
import { coverUrl } from '../api/images';
import { toIpcError } from '../api/ipc';
import { errorText } from '../app/errorText';
import { useEngineStatus, useSettings } from '../app/queries';
import { useMatches } from '../features/search/useMatches';
import { cardFacts, showTitle, titleLang } from '../features/show/facts';
import { showKey } from '../features/show/show';
import { useShowStore } from '../features/show/store';
import { useRematch } from '../features/show/useRematch';
import { Facts } from './Facts';
import { LoadError } from './LoadError';
import { Button } from './ui/Button';
import { Dialog, DialogClose } from './ui/Dialog';
import { useHeldError } from './useHeldError';
import { useFocusAfter } from './useHeldFocus';
import { Input } from './ui/Input';
import { RadioGroup } from './ui/RadioGroup';
import { Waiting } from './Waiting';

type Kind = 'entry' | 'result';

interface Choice {
  value: string;
  title: string;
  facts?: readonly string[];
  image?: string;
  current: boolean;
  pick: Rematch;
}

export function WrongShowDialog({
  open,
  onClose,
  show,
  catalog,
  onNewAddress,
  returnFocus,
}: {
  open: boolean;
  onClose: () => void;
  show: WantedShow;
  catalog: CatalogShow;
  /** The show is the same, and the source is asked at another address. */
  onNewAddress: () => void;
  returnFocus: () => HTMLElement | null;
}) {
  const { t } = useTranslation(['show', 'common']);
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  // An entry is changed through an address that leads to the show.
  const movable = 'local' in show || catalog.source_ref !== null;
  const [kind, setKind] = useState<Kind>(movable ? 'entry' : 'result');
  const [pick, setPick] = useState<Rematch>();
  const [step, setStep] = useState<'choose' | 'confirm' | 'back'>('choose');
  const rematch = useRematch(show, onClose, onNewAddress);
  const info = catalog.info;
  const matched = (info && showTitle(info, language)) || (catalog.anilist_id !== null ? catalog.title : '');

  const choose = (next: Rematch | undefined) => {
    setPick(next);
    rematch.reset();
  };
  const save = (chosen: Rematch) => {
    // What the user did with the show goes along, so that is asked about first.
    const kept = catalog.library !== null || catalog.episodes.length > 0;
    const moves = 'anilist' in chosen && 'anilist' in show && chosen.anilist !== show.anilist;
    if (moves && kept && step !== 'confirm') setStep('confirm');
    else rematch.mutate(chosen);
  };
  // The name of the one chosen, for the question before anything moves.
  const [pickedTitle, setPickedTitle] = useState('');
  const picked = (choice: Choice) => {
    choose(choice.pick);
    setPickedTitle(choice.title);
  };

  // Another search unmarks: Save applies only what is listed and marked.
  const side = { show, catalog, onPick: picked, onSearch: () => choose(undefined) };

  const failed = rematch.error && toIpcError(rematch.error);
  const problem = failed && (
    <p role="alert" className="w-full text-danger">
      {failed.code === 'engine.result_shifted' ? t('wrong_show.no_address') : errorText(failed).body}
    </p>
  );

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => !next && onClose()}
      title={t('wrong_show.title')}
      busy={rematch.isPending}
      returnFocus={returnFocus}
      actions={
        <>
          {problem}
          {step === 'confirm' ? (
            <>
              {/* The one that changes nothing has the focus. */}
              <Button key="back" autoFocus disabled={rematch.isPending} onClick={() => setStep('back')}>
                {t('wrong_show.back')}
              </Button>
              <Button key="move" variant="primary" loading={rematch.isPending} onClick={() => pick && save(pick)}>
                {t(catalog.moves_along ? 'wrong_show.confirm_action' : 'wrong_show.save')}
              </Button>
            </>
          ) : (
            <>
              <DialogClose render={<Button disabled={rematch.isPending}>{t('common:cancel')}</Button>} />
              <Button
                key="save"
                variant="primary"
                autoFocus={step === 'back'}
                disabled={!pick}
                loading={rematch.isPending}
                onClick={() => pick && save(pick)}
              >
                {t('wrong_show.save')}
              </Button>
            </>
          )}
        </>
      }
    >
      {step === 'confirm' && (
        <div className="flex flex-col gap-2">
          <p>
            <Trans
              t={t}
              i18nKey={catalog.moves_along ? 'wrong_show.confirm' : 'wrong_show.confirm_stays'}
              values={{ title: pickedTitle }}
              components={[<span key="title" lang={titleLang(pickedTitle)} />]}
            />
          </p>
        </div>
      )}
      {/* Hidden and not gone during the question: the search and its choice are there on the way back. */}
      <div hidden={step === 'confirm'} className="flex flex-col gap-4">
        <dl className="flex flex-col gap-2">
          {catalog.source_title && (
            <div>
              <dt className="text-caption text-text-muted">{t('wrong_show.source_calls')}</dt>
              <dd lang={titleLang(catalog.source_title)}>{catalog.source_title}</dd>
            </div>
          )}
          <div>
            <dt className="text-caption text-text-muted">{t('wrong_show.matched_to')}</dt>
            <dd>
              <span lang={titleLang(matched)}>{matched || t('wrong_show.not_matched')}</span>
              {info && (
                <span className="block text-caption text-text-muted">
                  <Facts facts={cardFacts(info)} />
                </span>
              )}
            </dd>
          </div>
        </dl>
        <RadioGroup<Kind>
          label={t('wrong_show.change')}
          hideLabel
          stacked
          options={[
            {
              value: 'entry',
              label: t('local' in show ? 'wrong_show.first_entry' : 'wrong_show.entry'),
              disabled: !movable,
            },
            { value: 'result', label: t('wrong_show.result') },
          ]}
          value={kind}
          onChange={(next) => {
            setKind(next);
            choose(undefined);
          }}
        />
        {/* Both stay, so that each keeps its search while the other is looked at. */}
        <div hidden={kind !== 'entry'}>
          <Entries {...side} pick={kind === 'entry' ? pick : undefined} />
        </div>
        <div hidden={kind !== 'result'}>
          <Results {...side} pick={kind === 'result' ? pick : undefined} />
        </div>
      </div>
    </Dialog>
  );
}

interface Side {
  show: WantedShow;
  catalog: CatalogShow;
  pick: Rematch | undefined;
  onPick: (choice: Choice) => void;
  onSearch: () => void;
}

/** After Retry the focus goes back to what was searched. */
function useBackToField() {
  const side = useRef<HTMLDivElement>(null);
  const holdingRetry = useFocusAfter(() => side.current?.querySelector('input'));
  return { side, holdingRetry };
}

/** A field and the search it starts. Nothing is asked before it is sent. */
function useSubmitted(initial: string, onSearch: () => void) {
  const [typed, setTyped] = useState(initial);
  const [term, setTerm] = useState<string>();
  const submit = (event: SubmitEvent, query: { isFetching: boolean; refetch: () => unknown }) => {
    event.preventDefault();
    const next = typed.trim();
    if (!next) return;
    onSearch();
    if (next !== term) setTerm(next);
    // The same words once more are asked again, unless they are still being asked.
    else if (!query.isFetching) void query.refetch();
  };
  return { typed, setTyped, term, submit };
}

function SearchForm({
  label,
  value,
  onChange,
  onSubmit,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  onSubmit: (event: SubmitEvent) => void;
}) {
  const { t } = useTranslation('show');
  return (
    // `contents` would drop the form's role in some readers.
    <form onSubmit={onSubmit} className="flex items-end gap-2">
      <Input label={label} value={value} onValueChange={onChange} className="min-w-0 flex-1" />
      <Button type="submit">{t('wrong_show.search')}</Button>
    </form>
  );
}

function Choices({
  label,
  choices,
  pick,
  onPick,
}: {
  label: string;
  choices: Choice[];
  pick: Rematch | undefined;
  onPick: (choice: Choice) => void;
}) {
  const { t } = useTranslation('show');
  const chosen = choices.find((choice) => pick && JSON.stringify(choice.pick) === JSON.stringify(pick));
  return (
    <RadioGroup
      label={label}
      hideLabel
      stacked
      value={chosen?.value ?? null}
      onChange={(value) => onPick(choices.find((choice) => choice.value === value)!)}
      options={choices.map((choice) => ({
        value: choice.value,
        label: (
          <span className="flex min-w-0 items-center gap-3 py-1">
            {choice.image !== undefined && <Thumb src={choice.image} />}
            <span className="min-w-0">
              <span lang={titleLang(choice.title)} className="block">
                {choice.title}
              </span>
              {choice.facts && (
                <span className="block text-caption text-text-muted">
                  <Facts facts={choice.facts} />
                </span>
              )}
              {choice.current && <span className="block text-caption text-accent">{t('wrong_show.current')}</span>}
            </span>
          </span>
        ),
      }))}
    />
  );
}

/** A small poster beside a choice, which its title names. */
function Thumb({ src }: { src: string }) {
  const [failed, setFailed] = useState(false);
  return (
    <span aria-hidden="true" className="h-15 w-10 shrink-0 overflow-hidden rounded-sm bg-surface-3">
      {src && !failed && <img src={src} alt="" className="size-full object-cover" onError={() => setFailed(true)} />}
    </span>
  );
}

function Searching({ on }: { on: 'source' | 'anilist' }) {
  const { t } = useTranslation('search');
  return (
    <Waiting on={on}>
      <p className="text-text-muted">{t('searching')}</p>
    </Waiting>
  );
}

/** What a screen reader is told of a search, in a place that is there before the answer. */
function Announced({ searching, count }: { searching: boolean; count: number }) {
  const { t } = useTranslation('search');
  return (
    <p role="status" className="sr-only">
      {searching ? t('searching') : count > 0 ? t('count', { count }) : ''}
    </p>
  );
}

function Entries({ show, catalog, pick, onPick, onSearch }: Side) {
  const { t } = useTranslation('show');
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  const form = useSubmitted(catalog.title, onSearch);
  const entries = useQuery({
    queryKey: ['catalog_search_metadata', form.term],
    queryFn: () => commands.catalog_search_metadata(form.term!),
    enabled: form.term !== undefined,
  });
  const error = useHeldError(entries, form.term);
  const { side, holdingRetry } = useBackToField();
  const title = (info: ShowInfo) => showTitle(info, language) ?? t('untitled');
  const choices = (entries.data ?? []).map((info) => ({
    value: String(info.anilist_id),
    title: title(info),
    facts: cardFacts(info),
    image: info.poster ? coverUrl(info.anilist_id, 'large') : '',
    current: 'anilist' in show && info.anilist_id === show.anilist,
    pick: { anilist: info.anilist_id },
  }));

  return (
    <div ref={side} className="flex flex-col gap-2">
      <SearchForm
        label={t('wrong_show.anilist_field')}
        value={form.typed}
        onChange={form.setTyped}
        onSubmit={(event) => form.submit(event, entries)}
      />
      <Announced searching={entries.isFetching} count={entries.isError ? 0 : choices.length} />
      {error ? (
        <div {...holdingRetry}>
          <LoadError error={error} busy={entries.isFetching} onAction={() => void entries.refetch()} />
        </div>
      ) : entries.isFetching ? (
        <Searching on="anilist" />
      ) : choices.length > 0 ? (
        <Choices label={t('wrong_show.entries')} choices={choices} pick={pick} onPick={onPick} />
      ) : (
        entries.data && <p role="status">{t('wrong_show.none', { query: form.term })}</p>
      )}
    </div>
  );
}

/** A result of the source as a row. A search made here is not one to remember. */
function Results({ show, catalog, pick, onPick, onSearch }: Side) {
  const { t } = useTranslation('show');
  const settings = useSettings().data;
  const chosen = useShowStore((state) => state.modes[showKey(show)]);
  const mode = chosen ?? settings?.['playback.mode'] ?? 'sub';
  const perMode = useEngineStatus().data?.mode_scope === 'all';
  const form = useSubmitted(catalog.source_title ?? catalog.title, onSearch);
  const found = useQuery({
    queryKey: ['engine_search', form.term, perMode ? mode : 'any'],
    queryFn: () => commands.engine_search(form.term!, { mode, exact: false }),
    enabled: form.term !== undefined,
  });
  const error = useHeldError(found, form.term);
  const { side, holdingRetry } = useBackToField();
  // Which of them AniList flags as adult is known only from their match (G9).
  const matched = useMatches(found.data);
  const current = JSON.stringify(catalog.source_ref);
  const choices = (found.data ?? [])
    .map((result, at) => ({ result, match: matched?.[at] }))
    .filter(({ match }) => match?.outcome !== 'hidden')
    .map(({ result }) => ({
      value: JSON.stringify(result.source_ref),
      title: result.title || t('untitled'),
      current: JSON.stringify(result.source_ref) === current,
      pick: { source: result },
    }));
  const searching = found.isFetching || (found.data !== undefined && found.data.length > 0 && !matched);

  return (
    <div ref={side} className="flex flex-col gap-2">
      <SearchForm
        label={t('wrong_show.source_field')}
        value={form.typed}
        onChange={form.setTyped}
        onSubmit={(event) => form.submit(event, found)}
      />
      <Announced searching={searching} count={found.isError ? 0 : choices.length} />
      {error ? (
        <div {...holdingRetry}>
          <LoadError error={error} busy={found.isFetching} onAction={() => void found.refetch()} />
        </div>
      ) : searching ? (
        <Searching on="source" />
      ) : choices.length > 0 ? (
        <Choices label={t('wrong_show.results')} choices={choices} pick={pick} onPick={onPick} />
      ) : (
        found.data && <p role="status">{t('wrong_show.none', { query: form.term })}</p>
      )}
    </div>
  );
}
