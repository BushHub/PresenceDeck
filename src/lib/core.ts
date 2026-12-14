import { invoke } from '@tauri-apps/api/core';
import type { Locale } from './i18n';

/** Discord connection state as reported by the core. */
export type DiscordStatus = 'off';

/** Snapshot of the core state that the window shows. */
export interface AppState {
  version: string;
  locale: Locale;
  discord: DiscordStatus;
}

export function getAppState(): Promise<AppState> {
  return invoke<AppState>('app_state');
}

/** Closes the window. The core keeps running in the tray. */
export function hideToTray(): Promise<void> {
  return invoke('hide_to_tray');
}
