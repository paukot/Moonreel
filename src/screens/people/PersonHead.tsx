// SPDX-License-Identifier: GPL-3.0-or-later
import { ExternalLink } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { Person } from '../../api/bindings/Person';
import { anilistPicture } from '../../api/images';
import { openPage } from '../../app/openPage';
import { Facts } from '../../components/Facts';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Avatar } from '../../components/ui/Avatar';
import { Button } from '../../components/ui/Button';
import { titleLang } from '../../features/show/facts';

/** More than this is folded: about what fits beside the portrait. */
const LONG = 400;

/** Who somebody is, at the top of their page. */
export function PersonHead({
  person,
  facts,
  page,
  actions,
}: {
  person: Person;
  facts?: readonly string[];
  page: string;
  actions?: ReactNode;
}) {
  const { name, native_name, image_url, description } = person;
  return (
    <Head
      picture={<Avatar name={name} image={anilistPicture(image_url)?.src} size="lg" className="size-32 @md:size-40" />}
      name={name}
      page={page}
      actions={actions}
    >
      {native_name && native_name !== name && (
        <p lang={titleLang(native_name)} className="text-text-secondary">
          {native_name}
        </p>
      )}
      {!!facts?.length && (
        // AniList writes what somebody does in English.
        <p lang="en" className="flex flex-wrap text-caption text-text-secondary">
          <Facts facts={facts} />
        </p>
      )}
      {description && <Description text={description} />}
    </Head>
  );
}

export function Head({
  picture,
  name,
  page,
  actions,
  children,
}: {
  picture?: ReactNode;
  name: string;
  /** Its page on AniList. */
  page: string;
  actions?: ReactNode;
  children?: ReactNode;
}) {
  const { t } = useTranslation('show');
  return (
    <header className="flex flex-col items-start gap-6 @sm:flex-row">
      {picture}
      <div className="flex min-w-0 flex-col items-start gap-3">
        <ScreenHeading display>
          <span lang={titleLang(name)}>{name}</span>
        </ScreenHeading>
        {children}
        <div className="flex flex-wrap items-center gap-2">
          <Button icon={<ExternalLink />} onClick={() => openPage(page)}>
            {t('open_anilist')}
          </Button>
          {actions}
        </div>
      </div>
    </header>
  );
}

function Description({ text }: { text: string }) {
  const { t } = useTranslation('people');
  const [open, setOpen] = useState(false);
  const long = text.length > LONG;
  return (
    <>
      {/* AniList has it in English. */}
      <p
        lang="en"
        className={
          long && !open
            ? 'line-clamp-4 max-w-prose wrap-anywhere whitespace-pre-line'
            : 'max-w-prose wrap-anywhere whitespace-pre-line'
        }
      >
        {text}
      </p>
      {long && (
        <Button variant="ghost" aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? t('less') : t('read_on')}
        </Button>
      )}
    </>
  );
}
