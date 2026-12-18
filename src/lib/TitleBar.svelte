<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { hideToTray, type Frame } from './core';
  import { t } from './i18n';

  let { frame }: { frame: Frame } = $props();

  const appWindow = getCurrentWindow();
  let maximized = $state(false);
  let focused = $state(document.hasFocus());

  async function readMaximized(): Promise<void> {
    maximized = await appWindow.isMaximized();
  }

  function report(action: Promise<void>): void {
    action.catch((error: unknown) => {
      console.error(error);
    });
  }

  onMount(() => {
    // Maximizing, snapping and restoring all resize the window, so the
    // button learns its state from the size alone. The system frame on macOS
    // needs none of this.
    if (!frame.controls) {
      return;
    }
    report(readMaximized());
    const unlisten = appWindow.onResized(() => {
      report(readMaximized());
    });
    return () => {
      void unlisten.then((stopListening) => {
        stopListening();
      });
    };
  });
</script>

<svelte:window
  onfocus={() => {
    focused = true;
  }}
  onblur={() => {
    focused = false;
  }}
/>

<header class="titlebar" class:mac={!frame.controls} class:idle={!focused} data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region="deep">
    <svg viewBox="8 8 48 48" width="15" height="15" aria-hidden="true">
      <rect x="8" y="14" width="48" height="42" rx="12" fill="#4A4754" />
      <rect x="8" y="8" width="48" height="40" rx="12" fill="#F4F3F7" />
      <rect x="16" y="18" width="14" height="14" rx="4" fill="#2A2833" />
      <rect x="33" y="19" width="15" height="4" rx="2" fill="#2A2833" />
      <rect x="33" y="26.5" width="10" height="4" rx="2" fill="#2A2833" />
      <circle cx="29" cy="31" r="5" fill="#3DDC97" stroke="#F4F3F7" stroke-width="2.5" />
    </svg>
    <span>PresenceDeck</span>
  </div>
  {#if frame.controls}
    <div class="controls">
      <button
        type="button"
        tabindex="-1"
        aria-label={t('window.minimize')}
        title={t('window.minimize')}
        onclick={() => report(appWindow.minimize())}
      >
        <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
          <path d="M3 8c0-.28.22-.5.5-.5h9a.5.5 0 0 1 0 1h-9A.5.5 0 0 1 3 8" />
        </svg>
      </button>
      <button
        type="button"
        tabindex="-1"
        aria-label={maximized ? t('window.restore') : t('window.maximize')}
        title={maximized ? t('window.restore') : t('window.maximize')}
        onclick={() => report(appWindow.toggleMaximize())}
      >
        {#if maximized}
          <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
            <path
              d="M5.08 4c.21-.58.77-1 1.42-1H10a3 3 0 0 1 3 3v3.5c0 .65-.42 1.2-1 1.41V6a2 2 0 0 0-2-2zM4.5 5h5c.83 0 1.5.67 1.5 1.5v5c0 .83-.67 1.5-1.5 1.5h-5A1.5 1.5 0 0 1 3 11.5v-5C3 5.67 3.67 5 4.5 5m0 1a.5.5 0 0 0-.5.5v5c0 .28.22.5.5.5h5a.5.5 0 0 0 .5-.5v-5a.5.5 0 0 0-.5-.5z"
            />
          </svg>
        {:else}
          <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
            <path
              d="M2 4.5A2.5 2.5 0 0 1 4.5 2h7A2.5 2.5 0 0 1 14 4.5v7a2.5 2.5 0 0 1-2.5 2.5h-7A2.5 2.5 0 0 1 2 11.5zM4.5 3C3.67 3 3 3.67 3 4.5v7c0 .83.67 1.5 1.5 1.5h7c.83 0 1.5-.67 1.5-1.5v-7c0-.83-.67-1.5-1.5-1.5z"
            />
          </svg>
        {/if}
      </button>
      <button
        type="button"
        tabindex="-1"
        class="close"
        aria-label={t('window.close')}
        title={t('window.close')}
        onclick={() => report(hideToTray())}
      >
        <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
          <path
            d="m2.59 2.72.06-.07a.5.5 0 0 1 .63-.06l.07.06L8 7.29l4.65-4.64a.5.5 0 0 1 .7.7L8.71 8l4.64 4.65c.18.17.2.44.06.63l-.06.07a.5.5 0 0 1-.63.06l-.07-.06L8 8.71l-4.65 4.64a.5.5 0 0 1-.7-.7L7.29 8 2.65 3.35a.5.5 0 0 1-.06-.63l.06-.07z"
          />
        </svg>
      </button>
    </div>
  {/if}
</header>

<style>
  .titlebar {
    position: relative;
    z-index: 30;
    display: flex;
    align-items: center;
    height: var(--titlebar);
    flex: none;
    background: var(--chrome);
  }

  .brand {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 100%;
    padding-left: 14px;
    font-size: 12px;
    font-weight: 600;
    color: var(--tx3);
    transition: opacity 150ms var(--ease);
  }

  /* Room for the system buttons of macOS on the left. */
  .mac .brand {
    padding-left: 80px;
  }

  .controls {
    display: flex;
    height: 100%;
    color: var(--tx2);
    transition: opacity 150ms var(--ease);
  }

  /* Like the system frame: a window in the background has a dimmer title. */
  .idle .brand,
  .idle .controls {
    opacity: 0.55;
  }

  .controls button {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 46px;
    height: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    cursor: default;
    transition:
      background-color 150ms var(--ease),
      color 150ms var(--ease);
  }

  .controls button:hover {
    background: var(--hover);
    color: var(--tx);
  }

  .controls button:active {
    background: var(--active);
  }

  .controls .close:hover,
  .controls .close:active {
    background: var(--close);
    color: #ffffff;
  }

  .controls .close:active {
    filter: brightness(0.9);
  }
</style>
