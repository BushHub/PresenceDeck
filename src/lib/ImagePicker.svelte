<!--
  Picks the large or small image: from the built-in library, by link, or by
  the asset name of an own Discord app.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { ActivityImage } from './core';
  import Field from './Field.svelte';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import {
    CATEGORIES,
    KEYS,
    STYLES,
    assetName,
    classify,
    libraryLabel,
    libraryUrl,
    previewUrl,
    type Category,
    type LibraryStyle,
  } from './library';

  type Tab = 'library' | 'url' | 'app';
  type Check = 'idle' | 'checking' | 'ok' | 'error';

  let {
    small,
    image,
    sharedApp,
    onpick,
    oncancel,
  }: {
    small: boolean;
    image: ActivityImage;
    /** The profile uses the shared PresenceDeck app. */
    sharedApp: boolean;
    onpick: (image: string, text: string) => void;
    oncancel: () => void;
  } = $props();

  // The picker edits a copy and hands it back on "Choose".
  // svelte-ignore state_referenced_locally
  const initial = classify(image.image);
  let tab: Tab = $state(
    initial.kind === 'url' ? 'url' : initial.kind === 'asset' ? 'app' : 'library',
  );
  let style: LibraryStyle = $state(initial.kind === 'library' ? initial.style : 'k');
  let category: Category = $state('all');
  let query = $state('');
  let picked = $state(initial.kind === 'library' ? initial.key : null);
  let link = $state(initial.kind === 'url' ? initial.url : '');
  let asset = $state(initial.kind === 'asset' ? initial.key : '');
  // svelte-ignore state_referenced_locally
  let text = $state(image.text);
  let check: Check = $state('idle');
  let size = $state('');

  const shown = $derived.by(() => {
    const words = query.trim().toLowerCase();
    if (words === '') {
      return [...CATEGORIES[category]];
    }
    return KEYS.filter(
      (key) => libraryLabel(key).toLowerCase().includes(words) || key.includes(words),
    );
  });

  const value = $derived.by((): string => {
    switch (tab) {
      case 'library':
        return picked === null ? '' : assetName(style, picked);
      case 'url':
        return check === 'ok' ? link.trim() : '';
      case 'app':
        return asset.trim();
    }
  });
  const preview = $derived(previewUrl(value));

  // A link is checked by loading it, as Discord will.
  $effect(() => {
    const url = link.trim();
    if (!/^https?:\/\/\S+$/i.test(url)) {
      check = 'idle';
      return;
    }
    check = 'checking';
    const probe = new Image();
    const timer = setTimeout(() => {
      probe.src = url;
    }, 400);
    probe.onload = () => {
      size = `${probe.naturalWidth} × ${probe.naturalHeight}`;
      check = 'ok';
    };
    probe.onerror = () => {
      check = 'error';
    };
    return () => {
      clearTimeout(timer);
      probe.onload = null;
      probe.onerror = null;
    };
  });

  let dialog: HTMLElement | undefined = $state();
  onMount(() => {
    dialog?.focus();
  });

  function choose(): void {
    if (value !== '') {
      onpick(value, text);
    }
  }

  const footNote = $derived(
    tab === 'library'
      ? t('picker.libraryCount', { count: KEYS.length })
      : tab === 'url'
        ? t('picker.urlNote')
        : t('picker.appNote'),
  );
</script>

<div
  class="scrim"
  role="presentation"
  onclick={(event) => {
    if (event.target === event.currentTarget) {
      oncancel();
    }
  }}
  onkeydown={(event) => {
    if (event.key === 'Escape') {
      oncancel();
    }
  }}
>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="picker-title"
    tabindex="-1"
    bind:this={dialog}
  >
    <header>
      <h2 id="picker-title">{small ? t('picker.titleSmall') : t('picker.titleLarge')}</h2>
      <button type="button" class="b text icon" aria-label={t('action.close')} onclick={oncancel}>
        <Icon name="dismiss" />
      </button>
    </header>
    <div class="tabs" role="tablist">
      {#each [['library', t('picker.tab.library')], ['url', t('picker.tab.url')], ['app', t('picker.tab.app')]] as [id, title] (id)}
        <button
          type="button"
          role="tab"
          class="tab"
          aria-selected={tab === id}
          onclick={() => {
            tab = id as Tab;
          }}
        >
          {title}
        </button>
      {/each}
    </div>

    <div class="content">
      <div class="pane">
        {#if tab === 'library'}
          <div class="tools">
            <div class="search">
              <span class="glass"><Icon name="search" size={18} /></span>
              <input
                class="in"
                type="search"
                placeholder={t('picker.search')}
                aria-label={t('picker.search')}
                bind:value={query}
              />
            </div>
            <div class="seg" role="radiogroup" aria-label={t('picker.style')}>
              {#each STYLES as id (id)}
                <button
                  type="button"
                  role="radio"
                  aria-checked={style === id}
                  onclick={() => {
                    style = id;
                  }}
                >
                  {t(`picker.style.${id}`)}
                </button>
              {/each}
            </div>
          </div>
          {#if !sharedApp}
            <p class="note">
              <Icon name="warning" size={16} />
              {t('picker.libraryOwnApp')}
            </p>
          {/if}
          {#if query.trim() === ''}
            <div class="cats" role="tablist" aria-label={t('picker.sections')}>
              {#each Object.keys(CATEGORIES) as id (id)}
                <button
                  type="button"
                  role="tab"
                  class="cat"
                  aria-selected={category === id}
                  onclick={() => {
                    category = id as Category;
                  }}
                >
                  {t(`picker.cat.${id as Category}`)}
                </button>
              {/each}
            </div>
          {/if}
          {#if shown.length > 0}
            <div class="grid" role="radiogroup" aria-label={t('picker.tab.library')}>
              {#each shown as key (key)}
                <button
                  type="button"
                  class="tile"
                  role="radio"
                  aria-checked={picked === key}
                  onclick={() => {
                    picked = key;
                    if (text.trim() === '' || KEYS.some((k) => libraryLabel(k) === text)) {
                      text = libraryLabel(key);
                    }
                  }}
                  ondblclick={() => {
                    picked = key;
                    choose();
                  }}
                >
                  <span
                    class="pic"
                    class:px={style === 'c'}
                    style:background-image="url('{libraryUrl(style, key)}')"
                  ></span>
                  <span class="label">{libraryLabel(key)}</span>
                </button>
              {/each}
            </div>
          {:else}
            <div class="empty">
              <Icon name="search" size={32} />
              <strong>{t('picker.nothing', { query: query.trim() })}</strong>
              <span class="help">{t('picker.nothingHint')}</span>
              <button
                type="button"
                class="b"
                onclick={() => {
                  tab = 'url';
                }}
              >
                <Icon name="link" size={16} />{t('picker.tab.url')}
              </button>
            </div>
          {/if}
        {:else if tab === 'url'}
          <div class="stack">
            <Field
              label={t('picker.urlLabel')}
              type="url"
              placeholder="https://"
              max={256}
              help={t('picker.urlHelp')}
              bind:value={link}
            />
            {#if check === 'checking'}
              <div class="status"><span class="spin"></span>{t('picker.checking')}</div>
            {:else if check === 'ok'}
              <div class="result">
                <span class="thumb" style:background-image="url('{link.trim()}')"></span>
                <span class="grow">
                  <strong>{t('picker.urlOk')}</strong>
                  <span class="help">{size}</span>
                </span>
                <span class="good"><Icon name="check" size={22} /></span>
              </div>
            {:else if check === 'error'}
              <div class="result">
                <span class="bad"><Icon name="warning" /></span>
                <span class="grow">
                  <strong>{t('picker.urlError')}</strong>
                  <span class="help">{t('picker.urlErrorHint')}</span>
                </span>
              </div>
            {/if}
          </div>
        {:else if sharedApp}
          <div class="empty">
            <Icon name="app" size={32} />
            <strong>{t('picker.appNeeded')}</strong>
            <span class="help">{t('picker.appNeededHint')}</span>
            <button
              type="button"
              class="b"
              onclick={() => {
                tab = 'url';
              }}
            >
              <Icon name="link" size={16} />{t('picker.tab.url')}
            </button>
          </div>
        {:else}
          <div class="stack">
            <Field
              label={t('picker.assetLabel')}
              placeholder="my_picture"
              max={300}
              help={t('picker.assetHelp')}
              bind:value={asset}
            />
          </div>
        {/if}
      </div>

      <aside>
        <span class="lab">{t('picker.friendsSee')}</span>
        <div class="mini">
          {#if preview !== null}
            <span class="thumb big" class:round={small} style:background-image="url('{preview}')"
            ></span>
          {:else}
            <span class="thumb big none" class:round={small}><Icon name="image" size={22} /></span>
          {/if}
          {#if value !== '' && preview === null}
            <span class="help">{t('picker.assetPreview', { key: value })}</span>
          {/if}
        </div>
        <Field label={t('field.hover')} max={128} help={t('picker.hoverHelp')} bind:value={text} />
      </aside>
    </div>

    <footer>
      <span class="help grow">{footNote}</span>
      <button type="button" class="b text" onclick={oncancel}>{t('action.cancel')}</button>
      <button type="button" class="b go" disabled={value === ''} onclick={choose}>
        {t('action.choose')}
      </button>
    </footer>
  </div>
</div>

<style>
  /* The title bar stays usable over a dialog, as with the system frame. */
  .scrim {
    position: fixed;
    inset: var(--titlebar) 0 0;
    z-index: 20;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    background: var(--scrim);
    animation: fade 150ms var(--ease);
  }

  .dialog {
    display: flex;
    flex-direction: column;
    width: min(820px, 100%);
    height: min(624px, 100%);
    overflow: hidden;
    border-radius: 12px;
    outline: none;
    background: var(--base);
    box-shadow: var(--shadow);
    animation: rise 180ms var(--ease);
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(8px) scale(0.98);
    }
  }

  header {
    display: flex;
    align-items: center;
    padding: 18px 16px 0 24px;
  }

  h2 {
    flex: 1;
    margin: 0;
    font-size: 20px;
    font-weight: 700;
  }

  .tabs {
    display: flex;
    gap: 24px;
    padding: 0 24px;
    box-shadow: inset 0 -1px 0 var(--line);
  }

  .tab {
    height: 40px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--tx3);
    font: inherit;
    font-size: 15px;
    font-weight: 500;
    cursor: pointer;
  }

  .tab[aria-selected='true'] {
    color: var(--tx);
    font-weight: 600;
    box-shadow: inset 0 -2px 0 var(--tx);
  }

  .content {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .pane {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px 24px 0;
  }

  .tools {
    display: flex;
    gap: 10px;
  }

  .search {
    position: relative;
    flex: 1;
    display: flex;
    align-items: center;
  }

  .search .in {
    height: 38px;
    padding-left: 38px;
  }

  .glass {
    position: absolute;
    left: 11px;
    line-height: 0;
    color: var(--tx3);
  }

  .seg {
    display: flex;
    gap: 4px;
    padding: 3px;
    border-radius: 8px;
    background: var(--field);
  }

  .seg button {
    height: 32px;
    padding: 0 12px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--tx3);
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }

  .seg button[aria-checked='true'] {
    background: var(--btn);
    color: var(--tx);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.2);
  }

  .note {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin: 0;
    font-size: 13px;
    line-height: 18px;
    color: var(--warn);
  }

  .cats {
    display: flex;
    gap: 2px;
    margin: 0 -10px;
  }

  .cat {
    height: 30px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--tx3);
    font: inherit;
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    transition:
      background-color 150ms var(--ease),
      color 150ms var(--ease);
  }

  .cat:hover,
  .cat[aria-selected='true'] {
    background: var(--active);
    color: var(--tx);
  }

  .grid {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(88px, 1fr));
    align-content: start;
    gap: 4px 6px;
    margin: 0 -6px;
    padding: 4px 6px 16px;
    overflow-y: auto;
  }

  .tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 6px 2px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--tx2);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
    transition: background-color 150ms var(--ease);
  }

  .tile:hover {
    background: var(--hover);
  }

  .pic {
    display: block;
    width: 60px;
    height: 60px;
    flex: none;
    background: center / contain no-repeat;
    border-radius: 8px;
  }

  .pic.px {
    image-rendering: pixelated;
  }

  .tile[aria-checked='true'] .pic {
    box-shadow:
      0 0 0 2px var(--base),
      0 0 0 4px var(--go);
  }

  .tile[aria-checked='true'] .label {
    color: var(--tx);
  }

  .label {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 0 40px 40px;
    text-align: center;
    color: var(--tx3);
  }

  .empty strong {
    color: var(--tx);
    font-size: 16px;
    font-weight: 600;
  }

  .empty .b {
    margin-top: 6px;
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .status {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 14px;
    color: var(--tx2);
  }

  .spin {
    width: 16px;
    height: 16px;
    border: 2px solid var(--line2);
    border-top-color: var(--tx2);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .result {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px;
    border-radius: 8px;
    background: var(--raised);
  }

  .result strong {
    font-size: 14px;
    font-weight: 600;
  }

  .grow {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .good {
    line-height: 0;
    color: var(--led);
  }

  .bad {
    line-height: 0;
    color: var(--danger);
  }

  .thumb {
    display: block;
    flex: none;
    width: 56px;
    height: 56px;
    border-radius: 8px;
    background: center / contain no-repeat;
  }

  .thumb.big {
    width: 72px;
    height: 72px;
  }

  .thumb.round {
    border-radius: 50%;
  }

  .thumb.none {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--field);
    color: var(--tx3);
  }

  aside {
    width: 260px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 20px;
    background: var(--side);
  }

  aside :global(.in) {
    background: var(--base);
  }

  .mini {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    border-radius: 8px;
    background: var(--raised);
  }

  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 14px 16px 14px 24px;
    background: var(--side);
    box-shadow: inset 0 1px 0 var(--line);
  }

  footer .grow {
    flex: 1;
  }
</style>
