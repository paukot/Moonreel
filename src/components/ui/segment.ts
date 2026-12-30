// SPDX-License-Identifier: GPL-3.0-or-later

/** How the sign of the current choice goes to the next one. It lies under the words. */
export const glide =
  'pointer-events-none absolute top-0 left-0 -z-1 transition-[translate,width,height] duration-(--duration-base) ease-standard';

/**
 * The look of a switch with a few choices, whether they are radios or tabs. Which one is chosen
 * is for each to add, after its own state attribute.
 */
export const segment = {
  // One line is as high as any control, outline included.
  track:
    'relative isolate flex min-h-9 w-fit max-w-full flex-wrap rounded-md border border-control-border bg-surface-1 controller:min-h-12',
  // Half a step less than the track, which is the room its outline takes.
  choice:
    'inline-flex min-h-8.5 items-center justify-center rounded-sm px-4 text-center text-label wrap-anywhere text-text-secondary select-none hover:bg-surface-3 hover:text-text controller:min-h-11.5',
  // The ring, not only the colour, says which one is chosen.
  sign: 'rounded-sm bg-accent-subtle inset-ring inset-ring-accent',
};
