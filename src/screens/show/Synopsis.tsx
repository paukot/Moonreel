// SPDX-License-Identifier: GPL-3.0-or-later
import { useCallback, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../components/ui/Button';
import { cn } from '../../components/ui/cn';

/** Three lines of what a show is about, and the rest on request. */
export function Synopsis({ text }: { text: string }) {
  const { t } = useTranslation('show');
  const [open, setOpen] = useState(false);
  const [cut, setCut] = useState(false);
  const watch = useCallback((paragraph: HTMLParagraphElement | null) => {
    if (!paragraph) return undefined;
    const observer = new ResizeObserver(() => setCut(paragraph.scrollHeight > paragraph.clientHeight));
    observer.observe(paragraph);
    return () => observer.disconnect();
  }, []);

  return (
    <section aria-labelledby="synopsis" className="flex flex-col items-start gap-2">
      <h2 id="synopsis" className="sr-only">
        {t('synopsis')}
      </h2>
      <p
        ref={watch}
        // AniList writes it in English.
        lang="en"
        className={cn('max-w-prose text-body-lg wrap-anywhere whitespace-pre-line', !open && 'line-clamp-3')}
      >
        {text}
      </p>
      {/* Open, the text is not cut, and the button stays to close it. */}
      {(cut || open) && (
        <Button variant="ghost" aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? t('show_less') : t('show_more')}
        </Button>
      )}
    </section>
  );
}
