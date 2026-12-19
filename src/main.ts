import { mount } from 'svelte';
import { getCurrentWindow } from '@tauri-apps/api/window';
import App from './App.svelte';
import { getAppState } from './lib/core';
import { setLocale } from './lib/i18n';
import { followTheme } from './lib/theme';
import './styles.css';

async function start(): Promise<void> {
  const app = await getAppState();
  setLocale(app.locale);
  await followTheme(app.theme);
  if (app.frame.mica) {
    document.documentElement.dataset['mica'] = '';
  }
  const target = document.getElementById('app');
  if (target) {
    mount(App, { target, props: { app } });
  }
  // The core creates the window hidden, so it appears only after the first paint.
  await getCurrentWindow().show();
}

start().catch((error: unknown) => {
  console.error(error);
  void getCurrentWindow().show();
});
