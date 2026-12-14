<script lang="ts">
  import { hideToTray, type AppState } from './lib/core';
  import { t } from './lib/i18n';
  import appIcon from '../branding/icons/png/app/app-128.png';

  let { state }: { state: AppState } = $props();
</script>

<main>
  <header>
    <img class="logo" src={appIcon} alt="" width="56" height="56" />
    <div>
      <h1>PresenceDeck</h1>
      <p class="muted">{t('app.subtitle')}</p>
    </div>
  </header>

  <p>{t('app.skeleton')}</p>

  <div class="status">
    <span class="dot" data-status={state.discord}></span>
    {t('discord.status.off')}
  </div>

  <footer>
    <button type="button" onclick={() => void hideToTray()}>{t('window.toTray')}</button>
    <p class="muted small">{t('window.toTrayHint')}</p>
    <p class="muted small">{t('app.version', { version: state.version })}</p>
  </footer>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    gap: 20px;
    max-width: 560px;
    margin: 0 auto;
    padding: 48px 32px;
  }

  header {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  h1 {
    margin: 0;
    font-size: 24px;
    font-weight: 600;
  }

  p {
    margin: 0;
    line-height: 1.5;
  }

  .muted {
    color: var(--text-muted);
  }

  .small {
    font-size: 13px;
  }

  .status {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
  }

  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    border: 2px solid var(--status-off);
  }

  footer {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }

  button {
    padding: 9px 16px;
    border: none;
    border-radius: 8px;
    background: var(--accent);
    color: var(--on-accent);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
    transition: background-color 150ms ease;
  }

  button:hover {
    background: var(--accent-hover);
  }

  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
