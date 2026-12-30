// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import { Checkbox } from '../../components/ui/Checkbox';
import { Segmented } from '../../components/ui/Segmented';
import { Slider } from '../../components/ui/Slider';
import { FACE_NAMES, FACES, nearest, STARS, STEPS, useScoreText, type Scale } from './score';

const MIDDLE = 50;
const NONE = 'none';

/** The score of a show in the way of the account. Null for none. */
export function ScoreField({
  scale,
  value,
  onChange,
}: {
  scale: Scale;
  value: number | null;
  onChange: (score: number | null) => void;
}) {
  const { t } = useTranslation(['library', 'common']);
  const text = useScoreText(scale);

  if (scale === 'stars' || scale === 'faces') {
    const choices: readonly number[] = scale === 'stars' ? STARS : FACES;
    return (
      <Segmented
        label={t('score.score')}
        value={value === null ? NONE : String(nearest(value, choices))}
        options={[
          { value: NONE, label: t('score.none') },
          ...choices.map((_, at) => ({
            value: String(at),
            label: scale === 'stars' ? String(at + 1) : t(FACE_NAMES[at] ?? FACE_NAMES[0]),
          })),
        ]}
        onChange={(next) => onChange(next === NONE ? null : (choices[Number(next)] ?? null))}
      />
    );
  }

  const step = STEPS[scale];
  const said = value === null ? t('score.none') : text(value).full;
  return (
    <div className="flex flex-col gap-1">
      <p className="flex flex-wrap justify-between gap-2 text-label text-text-secondary">
        <span>{t('score.score')}</span>
        <span className="text-numeric text-text">{said}</span>
      </p>
      <Slider
        label={t('score.score')}
        value={value ?? step}
        min={step}
        max={100}
        step={step}
        valueText={(next) => (value === null ? t('score.none') : text(next).full)}
        onChange={onChange}
        onCommit={onChange}
      />
      <Checkbox label={t('score.none')} checked={value === null} onChange={(none) => onChange(none ? null : MIDDLE)} />
    </div>
  );
}
