// SPDX-License-Identifier: GPL-3.0-or-later
import { useLayoutEffect, useState, type RefObject } from 'react';

/**
 * How the top bar gives way, from the roomiest form to the tightest (DESIGN.md, Top bar item),
 * and the room in rem that the search field has to keep in each: a comfortable one, then just
 * enough for its placeholder. The last one is taken whatever it leaves.
 */
const FORMS = [
  { name: 'full', field: 16 },
  { name: 'labels', field: 16 },
  { name: 'short', field: 9.6 },
  { name: 'icons', field: 0 },
] as const;

export type BarForm = (typeof FORMS)[number]['name'];

/**
 * The roomiest form in which everything fits. It is measured, because the length of the words
 * depends on the language and on the text size. The bar has the form as `data-form`, and the
 * search field takes what the rest of the bar leaves.
 */
export function useBarForm(bar: RefObject<HTMLElement | null>, field: RefObject<HTMLElement | null>): BarForm {
  const [form, setForm] = useState<BarForm>('full');
  useLayoutEffect(() => {
    const element = bar.current;
    if (!element) return;
    const fit = () => {
      const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
      // A bar that is not laid out has nothing to fit into.
      const fits = FORMS.find(({ name, field: room }) => {
        element.dataset.form = name;
        return !element.offsetWidth || (field.current?.offsetWidth ?? 0) >= room * rem;
      });
      setForm(fits?.name ?? 'icons');
    };
    fit();
    // The width of the window, and the height, which grows with the text size.
    const size = new ResizeObserver(fit);
    size.observe(element);
    // Other words, and the marks that come and go. The form itself is an attribute, and is not heard.
    const words = new MutationObserver(fit);
    words.observe(element, { childList: true, characterData: true, subtree: true });
    // The words are wider or narrower once their font is there. jsdom has no fonts.
    let mounted = true;
    void document.fonts?.ready.then(() => mounted && fit());
    return () => {
      mounted = false;
      size.disconnect();
      words.disconnect();
    };
  }, [bar, field]);
  return form;
}
