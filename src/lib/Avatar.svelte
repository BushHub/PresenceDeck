<!--
  A Discord avatar with its decoration, or the first letter of `fallback`
  when no account is known. Animated pictures play only with `animate`.
-->
<script lang="ts">
  import { animatedAvatar, avatarUrl, decorationUrl } from './account';
  import type { Account } from './core';

  let {
    account,
    fallback,
    size,
    animate = false,
    decoration = true,
  }: {
    account: Account | null;
    fallback: string;
    size: number;
    animate?: boolean;
    decoration?: boolean;
  } = $props();

  const picture = $derived(
    account === null ? null : avatarUrl(account, animate && animatedAvatar(account)),
  );
  const frame = $derived(
    decoration && account?.decoration ? decorationUrl(account.decoration, animate) : null,
  );
</script>

<span class="avatar" style:width="{size}px" style:height="{size}px" aria-hidden="true">
  {#if picture !== null}
    <span class="picture" style:background-image="url('{picture}')"></span>
  {:else}
    <span class="letter" style:font-size="{Math.round(size * 0.38)}px">
      {fallback.slice(0, 1).toUpperCase()}
    </span>
  {/if}
  {#if frame !== null}
    <span class="frame" style:background-image="url('{frame}')"></span>
  {/if}
</span>

<style>
  .avatar {
    position: relative;
    display: block;
    flex: none;
  }

  .picture,
  .letter {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    border-radius: 50%;
    background: var(--btn) center / cover no-repeat;
    color: var(--tx2);
    font-weight: 700;
  }

  /* Discord draws decorations 1.2 times the avatar size, centered on it. */
  .frame {
    position: absolute;
    inset: -10%;
    background: center / contain no-repeat;
    pointer-events: none;
  }
</style>
