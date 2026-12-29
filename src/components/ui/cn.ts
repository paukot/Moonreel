// SPDX-License-Identifier: GPL-3.0-or-later
import { clsx, type ClassValue } from 'clsx';
import { extendTailwindMerge } from 'tailwind-merge';

// The theme's own names. Without them `text-label` counts as a colour, and a colour class
// that follows it drops the size. scripts/theme-names.test.mjs compares these with the theme.
export const THEME_NAMES = {
  text: [
    'display-lg',
    'display',
    'title-lg',
    'title',
    'heading',
    'body',
    'body-lg',
    'label',
    'caption',
    'numeric',
    'rank',
  ],
  shadow: ['raised', 'dialog'],
  ease: ['standard', 'exit'],
};

const merge = extendTailwindMerge({ extend: { theme: THEME_NAMES } });

/** Joins class names. A later one wins over an earlier one for the same property. */
export const cn = (...classes: ClassValue[]) => merge(clsx(classes));
