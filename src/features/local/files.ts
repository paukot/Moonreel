// SPDX-License-Identifier: GPL-3.0-or-later
// What is said of a file of the library.
import type { LocalMediaFile } from '../../api/bindings/LocalMediaFile';

/** The host gives a path as its system writes it. */
export const fileName = ({ path }: LocalMediaFile) => path.split(/[\\/]/).pop() || path;

/** Its picture and its sound, as far as its name says. */
export const fileTags = (file: LocalMediaFile): string[] =>
  [...new Set([file.resolution, file.video_codec, file.audio_tags, file.release_group])].filter(
    (tag): tag is string => !!tag,
  );
