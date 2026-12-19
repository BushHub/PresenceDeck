import { mount, unmount } from 'svelte';
import { getCurrentWindow } from '@tauri-apps/api/window';
import App from './App.svelte';
import Wizard from './Wizard.svelte';
import { getAppState, type AppState } from './lib/core';
import { setLocale } from './lib/i18n';
import { followTheme } from './lib/theme';
import './styles.css';

/** The first-run wizard until it is finished, then the editor. */
function show(target: HTMLElement, app: AppState): void {
  if (!app.firstRun) {
    mount(App, { target, props: { app } });
    return;
  }
  const wizard = mount(Wizard, {
    target,
    props: {
      app,
      onfinish: () => {
        void getAppState().then(async (next) => {
          await unmount(wizard);
          show(target, next);
        });
      },
    },
  });
}

async function start(): Promise<void> {
  const app = await getAppState();
  setLocale(app.locale);
  await followTheme(app.theme);
  if (app.frame.mica) {
    document.documentElement.dataset['mica'] = '';
  }
  const target = document.getElementById('app');
  if (target) {
    show(target, app);
  }
  // The core creates the window hidden, so it appears only after the first paint.
  await getCurrentWindow().show();
}

start().catch((error: unknown) => {
  console.error(error);
  void getCurrentWindow().show();
});
