import { mount } from 'svelte';
import Panel from './Panel.svelte';
import { closePanel, getAppState } from './lib/core';
import { setLocale } from './lib/i18n';
import './styles.css';

// The core shows the panel once it knows the panel's height, which the
// panel reports after its first paint.
async function start(): Promise<void> {
  const app = await getAppState();
  setLocale(app.locale);
  const target = document.getElementById('app');
  if (target) {
    mount(Panel, { target, props: { app } });
  }
}

start().catch((error: unknown) => {
  console.error(error);
  void closePanel();
});
