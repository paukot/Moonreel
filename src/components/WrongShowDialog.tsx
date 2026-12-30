// SPDX-License-Identifier: GPL-3.0-or-later
// "Wrong show?" (docs/02): what the show was found as, what it was matched to, and the way to
// set that right. Each opening is a dialog of its own, so it is mounted by a new key.
import { useQuery } from '@tanstack/react-query';
import { useRef, useState, type SubmitEvent } from 'react';
import { Trans, useTranslation } from 'react-i18next';
import type { AnilistId } from '../api/bindings/AnilistId';
import type { CatalogShow } from '../api/bindings/CatalogShow';
import type { ShowInfo } from '../api/bindings/ShowInfo';
import type { WantedShow } from '../api/bindings/WantedShow';
import { commands } from '../api/commands';
import { ASKED_ANEW } from '../app/lifetimes';
import { coverOf, type PictureSource } from '../api/images';
import { toIpcError } from '../api/ipc';
import { errorText } from '../app/errorText';
import { useSettings } from '../app/queries';
import { cardFacts, showTitle, titleLang } from '../features/show/facts';
import { useRematch } from '../features/show/useRematch';
import { Facts } from './Facts';
import { Picture } from './Picture';
import { LoadError } from './LoadError';
import { Button } from './ui/Button';
import { Dialog, DialogClose } from './ui/Dialog';
import { useHeldError } from './useHeldError';
import { useFocusAfter } from './useHeldFocus';
import { Input } from './ui/Input';
import { RadioGroup } from './ui/RadioGroup';
import { Waiting } from './Waiting';
import { useUsablePictures } from './useUsablePictures';

interface Choice {
  id: AnilistId;
  title: string;
  facts?: readonly string[];
  image?: PictureSource | null;
  current: boolean;
}

export function WrongShowDialog({
  open,
  onClose,
  show,
  catalog,
  returnFocus,
}: {
  open: boolean;
  onClose: () => void;
  show: WantedShow;
  catalog: CatalogShow;
  returnFocus: () => HTMLElement | null;
}) {
  const { t } = useTranslation(['show', 'common']);
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  const movable = 'local' in show || catalog.rematchable;
  const [pick, setPick] = useState<AnilistId>();
  const [step, setStep] = useState<'choose' | 'confirm' | 'back'>('choose');
  const rematch = useRematch(show, onClose);
  const info = catalog.info;
  const matched = (info && showTitle(info, language)) || (catalog.anilist_id !== null ? catalog.title : '');

  const choose = (next: AnilistId | undefined) => {
    setPick(next);
    rematch.reset();
  };
  const save = (chosen: AnilistId) => {
    // What the user did with the show goes along, so that is asked about first.
    const kept = catalog.library !== null || catalog.episodes.length > 0;
    const moves = 'anilist' in show && chosen !== show.anilist;
    if (moves && kept && step !== 'confirm') setStep('confirm');
    else rematch.mutate(chosen);
  };
  // The name of the one chosen, for the question before anything moves.
  const [pickedTitle, setPickedTitle] = useState('');
  const picked = (choice: Choice) => {
    choose(choice.id);
    setPickedTitle(choice.title);
  };

  // Another search unmarks: Save applies only what is listed and marked.
  const side = { show, catalog, onPick: picked, onSearch: () => choose(undefined) };

  const failed = rematch.error && toIpcError(rematch.error);
  const problem = failed && (
    <p role="alert" className="w-full text-danger">
      {failed.code === 'engine.result_shifted' ? t('wrong_show.fixed') : errorText(failed).body}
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
              <dt className="text-caption text-text-muted">{t('wrong_show.found_as')}</dt>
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
        {movable ? <Entries {...side} pick={pick} /> : <p>{t('wrong_show.fixed')}</p>}
      </div>
    </Dialog>
  );
}

interface Side {
  show: WantedShow;
  catalog: CatalogShow;
  pick: AnilistId | undefined;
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
  pick: AnilistId | undefined;
  onPick: (choice: Choice) => void;
}) {
  const { t } = useTranslation('show');
  const listed = choices.some((choice) => choice.id === pick);
  return (
    <RadioGroup
      label={label}
      hideLabel
      stacked
      value={listed ? String(pick) : null}
      onChange={(value) => onPick(choices.find((choice) => String(choice.id) === value)!)}
      options={choices.map((choice) => ({
        value: String(choice.id),
        label: (
          <span className="flex min-w-0 items-center gap-3 py-1">
            {choice.image !== undefined && <Thumb image={choice.image} />}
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
function Thumb({ image: wanted }: { image: PictureSource | null }) {
  const [usable, fail] = useUsablePictures();
  const image = usable(wanted);
  return (
    <span aria-hidden="true" className="h-15 w-10 shrink-0 overflow-hidden rounded-sm bg-surface-3">
      {image && <Picture image={image} width={{ base: 10 }} className="size-full" onFail={() => fail(image)} />}
    </span>
  );
}

function Searching() {
  const { t } = useTranslation('search');
  return (
    <Waiting on="anilist">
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
    staleTime: ASKED_ANEW,
    enabled: form.term !== undefined,
  });
  const error = useHeldError(entries, form.term);
  const { side, holdingRetry } = useBackToField();
  const title = (info: ShowInfo) => showTitle(info, language) ?? t('untitled');
  const choices = (entries.data ?? []).map((info) => ({
    id: info.anilist_id,
    title: title(info),
    facts: cardFacts(info),
    image: info.poster ? coverOf(info.anilist_id) : null,
    current: 'anilist' in show && info.anilist_id === show.anilist,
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
        <Searching />
      ) : choices.length > 0 ? (
        <Choices label={t('wrong_show.entries')} choices={choices} pick={pick} onPick={onPick} />
      ) : (
        entries.data && <p role="status">{t('wrong_show.none', { query: form.term })}</p>
      )}
    </div>
  );
}
