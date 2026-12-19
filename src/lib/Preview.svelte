<!--
  The activity as friends see it in a Discord profile popout. With `onpick`
  every part of the card is a button that selects it for editing.
-->
<script lang="ts" module>
  export type Part = 'image' | 'small' | 'name' | 'details' | 'state' | 'buttons';
</script>

<script lang="ts">
  import { avatarUrl, badgeUrl, displayName, mainColor } from './account';
  import Avatar from './Avatar.svelte';
  import type { Account, Profile } from './core';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { previewUrl } from './library';
  import { clockNow as time } from './ticker.svelte';
  import { timeLine } from './timeline';

  let {
    profile,
    account,
    on,
    launched,
    big = false,
    tinted = true,
    selected = null,
    onpick,
  }: {
    profile: Profile;
    /** The Discord account; `null` shows a placeholder. */
    account: Account | null;
    /** When the profile went on air; null previews it as if it started now. */
    on: number | null;
    launched: number;
    big?: boolean;
    /** Color the header after the avatar, as Discord does without a banner. */
    tinted?: boolean;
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
  const line = $derived(timeLine(profile, on ?? opened, launched, time.now));
  const name = $derived(account === null ? t('preview.you') : displayName(account));
  const badge = $derived(account?.tag ? badgeUrl(account.tag) : null);
  // Animated avatars and decorations play only under the pointer.
  let hovered = $state(false);
  // Without a banner Discord colors the header after the avatar.
  let header: string | null = $state(null);
  $effect(() => {
    header = null;
    if (account === null || !tinted) {
      return;
    }
    let current = true;
    void mainColor(avatarUrl(account)).then((color) => {
      if (current) {
        header = color;
      }
    });
    return () => {
      current = false;
    };
  });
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

<div
  class="card"
  class:big
  role="presentation"
  onmouseenter={() => {
    hovered = true;
  }}
  onmouseleave={() => {
    hovered = false;
  }}
>
  <div class="banner" style:background-color={header}></div>
  <div class="body">
    <div class="who">
      <div class="avatar">
        <Avatar {account} fallback={name} size={80} animate={hovered} />
        <i></i>
      </div>
      <div class="names">
        <span class="user">{name}</span>
        {#if account !== null}
          <span class="handle">
            {account.username}
            {#if account.tag}
              <span class="tag">
                {#if badge !== null}
                  <span class="badge" style:background-image="url('{badge}')"></span>
                {/if}
                {account.tag.text}
              </span>
            {/if}
          </span>
        {/if}
      </div>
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
    transition: background-color 0.2s;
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
    border-radius: 50%;
    background: var(--raised);
    box-shadow: 0 0 0 6px var(--raised);
  }

  .names {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .handle {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-size: 14px;
    color: var(--tx2);
  }

  .tag {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 4px;
    height: 20px;
    padding: 0 6px;
    border-radius: 5px;
    background: var(--active);
    color: var(--tx);
    font-size: 12px;
    font-weight: 700;
  }

  .badge {
    width: 14px;
    height: 14px;
    background: center / contain no-repeat;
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

  :global(:root[data-theme='light']) .time.game {
    color: #15805a;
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
