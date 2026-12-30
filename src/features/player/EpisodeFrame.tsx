// SPDX-License-Identifier: GPL-3.0-or-later
// The frame of an episode, or the show's own picture where there is none.
import type { WantedShow } from '../../api/bindings/WantedShow';
import { bannerOf, coverOf, frameOf } from '../../api/images';
import { Picture, type PictureWidth } from '../../components/Picture';
import { cn } from '../../components/ui/cn';
import { useUsablePictures } from '../../components/useUsablePictures';

export function EpisodeFrame({
  fileId,
  show,
  width,
  className,
}: {
  fileId: number | null | undefined;
  show: WantedShow | null;
  width: PictureWidth;
  className?: string;
}) {
  const [usable, fail] = useUsablePictures();
  const id = show && 'anilist' in show ? show.anilist : undefined;
  const image = [
    ...(fileId != null ? [frameOf(fileId)] : []),
    ...(id !== undefined ? [bannerOf(id), coverOf(id)] : []),
  ].find(usable);
  return (
    <span className={cn('block aspect-video shrink-0 overflow-hidden rounded-sm bg-surface-3', className)}>
      {image && (
        <Picture key={image.src} image={image} width={width} lazy className="size-full" onFail={() => fail(image)} />
      )}
    </span>
  );
}
