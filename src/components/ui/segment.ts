// SPDX-License-Identifier: GPL-3.0-or-later

/**
 * The look of a switch with a few choices, whether they are radios or tabs. Which one is chosen
 * is for each to add, after its own state attribute.
 */
export const segment = {
  // Not a full pill: choices that wrap onto a second line would stick out of its ends.
  track: 'flex w-fit max-w-full flex-wrap rounded-xl border border-control-border bg-surface-1',
  choice:
    'inline-flex min-h-9 items-center justify-center rounded-full px-4 text-center text-label wrap-anywhere text-text-secondary select-none hover:bg-surface-3 hover:text-text controller:min-h-12',
};
