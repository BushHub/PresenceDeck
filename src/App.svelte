<script lang="ts">
  import { onMount } from 'svelte';
  import { hideToTray, onDiscordStatus, type AppState, type DiscordStatus } from './lib/core';
  import { t } from './lib/i18n';
  import TestForm from './lib/TestForm.svelte';
  import appIcon from '../branding/icons/png/app/app-128.png';

  let { app }: { app: AppState } = $props();

  let live: DiscordStatus | null = $state(null);
  const discord = $derived(live ?? app.discord);

  onMount(() => {
    const unlisten = onDiscordStatus((status) => {
      live = status;
    });
    return () => {
      void unlisten.then((stop) => {
        stop();
      });
    };
  });

  /** Status lines under the indicator, most important first. */
  const lines = $derived.by((): string[] => {
    switch (discord.state) {
      case 'off':
        return [t('discord.status.off')];
      case 'waiting':
        return [
          t('discord.status.waiting', { seconds: discord.retryIn }),
          ...(discord.accessDenied ? [t('discord.status.accessDenied')] : []),
        ];
      case 'connected':
        return [
          discord.rejected
            ? t('discord.status.rejected', { message: discord.rejected })
            : discord.user
              ? t('discord.status.connectedAs', { user: discord.user })
              : t('discord.status.connected'),
          ...(discord.pendingIn === null
            ? []
            : [t('discord.status.pending', { seconds: discord.pendingIn })]),
        ];
      case 'invalidClientId':
        return [t('discord.status.invalidClientId')];
    }
  });

  const tone = $derived(
    discord.state === 'connected'
      ? discord.rejected
        ? 'error'
        : 'on'
      : discord.state === 'waiting'
        ? 'wait'
        : discord.state === 'invalidClientId'
          ? 'error'
          : 'off',
  );
</script>

<main>
  <header>
    <img class="logo" src={appIcon} alt="" width="48" height="48" />
    <div>
      <h1>PresenceDeck</h1>
      <p class="muted">{t('app.subtitle')}</p>
    </div>
  </header>

  <div class="intro">
    <h2>{t('test.title')}</h2>
    <p class="muted small">{t('test.note')}</p>
  </div>

  <TestForm sharedClientId={app.sharedClientId}>
    {#snippet status()}
      <section class="status" aria-live="polite">
        <span class="dot" data-tone={tone}></span>
        <div class="lines">
          {#each lines as line, i (i)}
            <p class:muted={i > 0} class:small={i > 0}>{line}</p>
          {/each}
        </div>
      </section>
    {/snippet}
  </TestForm>

  <footer>
    <button type="button" onclick={() => void hideToTray()}>{t('window.toTray')}</button>
    <p class="muted small">{t('window.toTrayHint')}</p>
    <p class="muted small">{t('app.version', { version: app.version })}</p>
  </footer>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    gap: 20px;
    max-width: 760px;
    margin: 0 auto;
    padding: 32px 32px 40px;
  }

  header {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  h1 {
    margin: 0;
    font-size: 22px;
    font-weight: 600;
  }

  h2 {
    margin: 0 0 4px;
    font-size: 16px;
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
    align-items: flex-start;
    gap: 12px;
    min-width: 0;
  }

  .lines {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .dot {
    flex: none;
    width: 10px;
    height: 10px;
    margin-top: 6px;
    border-radius: 50%;
    border: 2px solid var(--status-off);
    transition:
      background-color 200ms ease,
      border-color 200ms ease;
  }

  .dot[data-tone='on'] {
    border-color: var(--accent);
    background: var(--accent);
  }

  .dot[data-tone='wait'] {
    border-color: var(--status-wait);
  }

  .dot[data-tone='error'] {
    border-color: var(--danger);
    background: var(--danger);
  }

  footer {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }

  button {
    padding: 9px 16px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
    transition: border-color 150ms ease;
  }

  button:hover {
    border-color: var(--text-muted);
  }

  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
