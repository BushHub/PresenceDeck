import { onTheme } from './core';

/** The interface theme setting: as in the system, or always dark or light. */
export type Theme = 'system' | 'dark' | 'light';

export const THEMES: readonly Theme[] = ['system', 'dark', 'light'];

const system = window.matchMedia('(prefers-color-scheme: light)');
let current: Theme = 'system';

function paint(): void {
  const light = current === 'light' || (current === 'system' && system.matches);
  document.documentElement.dataset['theme'] = light ? 'light' : 'dark';
}

system.addEventListener('change', paint);

/** Shows `theme` on the page and follows the setting when it changes. */
export async function followTheme(theme: Theme): Promise<void> {
  current = theme;
  paint();
  await onTheme((next) => {
    current = next;
    paint();
  });
}
