// SPDX-License-Identifier: GPL-3.0-or-later
// A button of a controller as it is printed on that controller (docs/14, Controller mapping).
import { Circle, Menu, Plus, Square, Triangle, X, type LucideIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { GamepadAction } from '../api/bindings/GamepadAction';
import type { GamepadMake } from '../api/bindings/GamepadMake';

export type PadButton = Extract<
  GamepadAction,
  'a' | 'b' | 'x' | 'y' | 'lb' | 'rb' | 'lt' | 'rt' | 'start' | 'left_stick_click'
>;

const NAMES = [
  'controller.cross',
  'controller.circle',
  'controller.square',
  'controller.triangle',
  'controller.plus',
  'controller.menu',
] as const;

/** One that has a sign and no letter, with the key of its name, which is only read. */
interface Sign {
  Icon: LucideIcon;
  name: (typeof NAMES)[number];
}

const sign = (Icon: LucideIcon, name: Sign['name']): Sign => ({ Icon, name });
const MENU = sign(Menu, 'controller.menu');

/** By where the button is: what is A on one controller is B on another. */
const PRINTED: Record<GamepadMake, Record<PadButton, string | Sign>> = {
  xbox: { a: 'A', b: 'B', x: 'X', y: 'Y', lb: 'LB', rb: 'RB', lt: 'LT', rt: 'RT', start: MENU, left_stick_click: 'LS' },
  steamdeck: {
    a: 'A',
    b: 'B',
    x: 'X',
    y: 'Y',
    lb: 'L1',
    rb: 'R1',
    lt: 'L2',
    rt: 'R2',
    start: MENU,
    left_stick_click: 'L3',
  },
  nintendo: {
    a: 'B',
    b: 'A',
    x: 'Y',
    y: 'X',
    lb: 'L',
    rb: 'R',
    lt: 'ZL',
    rt: 'ZR',
    start: sign(Plus, 'controller.plus'),
    left_stick_click: 'LS',
  },
  playstation: {
    a: sign(X, 'controller.cross'),
    b: sign(Circle, 'controller.circle'),
    x: sign(Square, 'controller.square'),
    y: sign(Triangle, 'controller.triangle'),
    lb: 'L1',
    rb: 'R1',
    lt: 'L2',
    rt: 'R2',
    start: MENU,
    left_stick_click: 'L3',
  },
};

export function PadGlyph({ button, make }: { button: PadButton; make: GamepadMake }) {
  const { t } = useTranslation('common');
  const printed = PRINTED[make][button];
  return (
    <kbd className="inline-flex min-h-6 min-w-6 items-center justify-center rounded-full border border-control-border bg-surface-3 px-1.5 font-sans text-label text-text">
      {typeof printed === 'string' ? (
        printed
      ) : (
        <>
          <printed.Icon aria-hidden="true" className="size-3.5" />
          <span className="sr-only">{t(printed.name)}</span>
        </>
      )}
    </kbd>
  );
}
