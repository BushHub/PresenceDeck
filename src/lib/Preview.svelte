<!--
  The activity as friends see it in a Discord profile popout. With `onpick`
  every part of the card is a button that selects it for editing.
-->
<script lang="ts" module>
  export type Part = 'image' | 'small' | 'name' | 'details' | 'state' | 'buttons';
</script>

<script lang="ts">
  import type { Profile, Timer } from './core';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { previewUrl } from './library';
  import { clockNow as time } from './ticker.svelte';
  import { clock } from './time';

  let {
    profile,
    user,
    on,
    launched,
    big = false,
    selected = null,
    onpick,
  }: {
    profile: Profile;
    user: string | null;
    /** When the profile went on air; null previews it as if it started now. */
    on: number | null;
    launched: number;
    big?: boolean;
    selected?: Part | null;
    onpick?: (part: Part) => void;
  } = $props();

  // The preview of a profile off air starts its clock when it is opened.
  const opened = Date.now();

  const activity = $derived(profile.activity);
  const appName = $derived(
    activity.name.trim() || (profile.clientId.trim() ? t('preview.ownApp') : 'PresenceDeck'),
  );
  const large = $derived(previewUrl(activity.large.image));
  const small = $derived(activity.small.image.trim() ? previewUrl(activity.small.image) : null);
  const hasLarge = $derived(activity.large.image.trim() !== '');
  const hasSmall = $derived(activity.small.image.trim() !== '');
  const buttons = $derived(
    activity.buttons.filter((b) => b.label.trim() !== '' && b.url.trim() !== '').slice(0, 2),
  );
  const party = $derived(
    activity.party.size === null
      ? ''
      : activity.party.max === null
        ? t('preview.partySize', { size: activity.party.size })
        : t('preview.party', { size: activity.party.size, max: activity.party.max }),
  );
  const progress = $derived(
    profile.timer.mode === 'range' &&
      (activity.kind === 'listening' || activity.kind === 'watching'),
  );

  interface Line {
    text: string;
    /** 0..1 for a progress bar. */
    share: number | null;
    total: string;
    /** Discord shows a game's time as a bare green clock with a gamepad. */
    game: boolean;
  }

  function timeLine(timer: Timer, now: number): Line | null {
    const start = on ?? opened;
    const minutes = (m: number): number => start + m * 60_000;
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
        if (!progress) {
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

  const elapsed = (ms: number): Line =>
    activity.kind === 'playing'
      ? { text: clock(ms), share: null, total: '', game: true }
      : { text: t('preview.elapsed', { time: clock(ms) }), share: null, total: '', game: false };
  const left = (ms: number): Line => ({
    text: t('preview.left', { time: clock(ms) }),
    share: null,
    total: '',
    game: false,
  });

  const line = $derived(timeLine(profile.timer, time.now));
  const initial = $derived((user ?? t('preview.you')).slice(0, 1).toUpperCase());
</script>

{#snippet part(name: Part, cls: string, content: () => ReturnType<import('svelte').Snippet>)}
  {#if onpick}
    <button
      type="button"
      class="pick {cls}"
      class:on={selected === name}
      onclick={() => {
        onpick(name);
      }}
    >
      {@render content()}
    </button>
  {:else}
    <span class={cls}>{@render content()}</span>
  {/if}
{/snippet}

{#snippet picture(url: string | null, filled: boolean, round: boolean)}
  {#if url !== null}
    <span class="img" class:round style:background-image="url('{url}')"></span>
  {:else}
    <span class="img empty" class:round class:filled>
      <Icon name="image" size={round ? 12 : 22} />
    </span>
  {/if}
{/snippet}

<div class="card" class:big>
  <div class="banner"></div>
  <div class="body">
    <div class="who">
      <div class="avatar">
        <span>{initial}</span>
        <i></i>
      </div>
      <span class="user">{user ?? t('preview.you')}</span>
    </div>
    <div class="activity">
      <span class="kind">{t(`preview.kind.${activity.kind}`)}</span>
      <div class="main">
        {#if hasLarge || onpick}
          <div class="art">
            {#snippet largeArt()}
              {@render picture(large, hasLarge, false)}
            {/snippet}
            {@render part('image', 'large', largeArt)}
            {#if hasSmall || (onpick && hasLarge)}
              <div class="small-wrap">
                {#snippet smallArt()}
                  {@render picture(small, hasSmall, true)}
                {/snippet}
                {@render part('small', 'small', smallArt)}
              </div>
            {/if}
          </div>
        {/if}
        <div class="lines">
          {#snippet nameText()}{appName}{/snippet}
          {@render part('name', 'name', nameText)}
          {#if activity.details.trim() || onpick}
            {#snippet detailsText()}{activity.details.trim() || t('preview.addDetails')}{/snippet}
            <span class="line" class:placeholder={!activity.details.trim()}>
              {@render part('details', '', detailsText)}
            </span>
          {/if}
          {#if activity.state.trim() || onpick}
            {#snippet stateText()}{activity.state.trim() || t('preview.addState')}{/snippet}
            <span class="line" class:placeholder={!activity.state.trim()}>
              {@render part('state', '', stateText)}
            </span>
          {/if}
          {#if party || (line && line.share === null)}
            <span class="meta">
              {#if party}
                <span class="party"><Icon name="people" size={14} />{party}</span>
              {/if}
              {#if line && line.share === null}
                <span class="time" class:game={line.game}>
                  {#if line.game}<Icon name="games" size={14} />{/if}{line.text}
                </span>
              {/if}
            </span>
          {/if}
        </div>
      </div>
      {#if line && line.share !== null}
        <div class="progress">
          <div class="track"><div class="fill" style:width="{line.share * 100}%"></div></div>
          <div class="ends"><span>{line.text}</span><span>{line.total}</span></div>
        </div>
      {/if}
      {#if buttons.length > 0 || onpick}
        {#snippet buttonsContent()}
          {#if buttons.length > 0}
            {#each buttons as button, i (i)}
              <span class="btn">{button.label}</span>
            {/each}
          {:else}
            <span class="btn placeholder">{t('preview.addButton')}</span>
          {/if}
        {/snippet}
        {@render part('buttons', 'buttons', buttonsContent)}
      {/if}
    </div>
  </div>
</div>

<style>
  .card {
    width: 300px;
    flex: none;
    overflow: hidden;
    border-radius: 10px;
    background: var(--raised);
    box-shadow: var(--shadow);
  }

  .card.big {
    width: 380px;
  }

  .banner {
    height: 64px;
    background: var(--banner);
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 0 16px 16px;
  }

  .who {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .avatar {
    position: relative;
    width: 80px;
    height: 80px;
    margin-top: -40px;
  }

  .avatar span {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 80px;
    height: 80px;
    border-radius: 50%;
    background: var(--btn);
    box-shadow: 0 0 0 6px var(--raised);
    color: var(--tx2);
    font-size: 30px;
    font-weight: 700;
  }

  .avatar i {
    position: absolute;
    right: 0;
    bottom: 2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--led);
    box-shadow: 0 0 0 5px var(--raised);
  }

  .user {
    font-size: 20px;
    font-weight: 700;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .activity {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: 8px;
    background: var(--base);
  }

  .kind {
    font-size: 12px;
    font-weight: 600;
    color: var(--tx2);
  }

  .main {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .art {
    position: relative;
    flex: none;
    width: 60px;
    height: 60px;
  }

  .big .art {
    width: 72px;
    height: 72px;
  }

  .img {
    display: block;
    width: 100%;
    height: 100%;
    border-radius: 8px;
    background: center / contain no-repeat;
  }

  .img.round {
    border-radius: 50%;
  }

  .img.empty {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--field);
    color: var(--tx3);
  }

  .img.empty:not(.filled) {
    box-shadow: inset 0 0 0 1px var(--line2);
    background: transparent;
  }

  .large {
    display: block;
    width: 100%;
    height: 100%;
  }

  .small-wrap {
    position: absolute;
    right: -5px;
    bottom: -5px;
    width: 24px;
    height: 24px;
    padding: 2px;
    border-radius: 50%;
    background: var(--base);
  }

  .small {
    display: block;
    width: 20px;
    height: 20px;
    border-radius: 50%;
  }

  .lines {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 1px;
    min-width: 0;
    font-size: 13px;
    line-height: 18px;
  }

  .lines > :global(*) {
    max-width: 100%;
  }

  .name {
    font-size: 14px;
    font-weight: 700;
  }

  .line,
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .placeholder {
    color: var(--tx3);
  }

  .meta {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 2px;
    color: var(--tx2);
    font-size: 12px;
  }

  .party,
  .time {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .time {
    font-variant-numeric: tabular-nums;
  }

  .time.game {
    color: var(--led);
  }

  @media (prefers-color-scheme: light) {
    .time.game {
      color: #15805a;
    }
  }

  .progress {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
    color: var(--tx2);
    font-variant-numeric: tabular-nums;
  }

  .track {
    height: 4px;
    overflow: hidden;
    border-radius: 2px;
    background: var(--btn);
  }

  .fill {
    height: 100%;
    background: var(--tx);
  }

  .ends {
    display: flex;
    justify-content: space-between;
  }

  .buttons {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .btn {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 32px;
    padding: 0 12px;
    overflow: hidden;
    border-radius: 6px;
    background: var(--btn);
    font-size: 14px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .btn.placeholder {
    background: transparent;
    box-shadow: inset 0 0 0 1px var(--line2);
    color: var(--tx3);
  }

  /* Card mode: every part is a button. */
  .pick {
    padding: 0 4px;
    margin: 0 -4px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: box-shadow 150ms var(--ease);
  }

  .pick:hover {
    outline: 1px dashed var(--tx3);
    outline-offset: 2px;
  }

  .pick.on {
    box-shadow: 0 0 0 2px var(--go);
  }

  .pick.large,
  .pick.small {
    padding: 0;
    margin: 0;
  }

  .pick.small {
    border-radius: 50%;
  }

  .pick.buttons {
    padding: 0;
    margin: 0;
    width: 100%;
  }
</style>
