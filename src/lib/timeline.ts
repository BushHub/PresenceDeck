import type { Profile } from './core';
import { t } from './i18n';
import { clock } from './time';

/** The time line of an activity card. */
export interface Line {
  text: string;
  /** 0..1 for a progress bar. */
  share: number | null;
  total: string;
  /** Discord shows a game's time as a bare green clock with a gamepad. */
  game: boolean;
}

/**
 * What the card shows for the timer of `profile` at `now`, when the profile
 * went on air at `start` and the app started at `launched`. Milliseconds.
 */
export function timeLine(
  profile: Profile,
  start: number,
  launched: number,
  now: number,
): Line | null {
  const { kind } = profile.activity;
  const timer = profile.timer;
  const minutes = (m: number): number => start + m * 60_000;
  const elapsed = (ms: number): Line =>
    kind === 'playing'
      ? { text: clock(ms), share: null, total: '', game: true }
      : { text: t('preview.elapsed', { time: clock(ms) }), share: null, total: '', game: false };
  const left = (ms: number): Line => ({
    text: t('preview.left', { time: clock(ms) }),
    share: null,
    total: '',
    game: false,
  });
  switch (timer.mode) {
    case 'off':
      return null;
    case 'sinceOn':
      return elapsed(now - start);
    case 'sinceLaunch':
      return elapsed(now - launched);
    case 'since':
      return elapsed(now - timer.start);
    case 'countdown':
      return left(minutes(timer.minutes) - now);
    case 'range': {
      const end = minutes(timer.minutes);
      // Discord draws a progress bar only for Listening and Watching.
      if (kind !== 'listening' && kind !== 'watching') {
        return left(end - now);
      }
      const length = end - start;
      const passed = Math.min(Math.max(now - start, 0), length);
      return {
        text: clock(passed),
        share: length > 0 ? passed / length : 1,
        total: clock(length),
        game: false,
      };
    }
  }
}
