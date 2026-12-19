<!-- The app icon: the light keycap with an activity card and a status light. -->
<script lang="ts">
  let { size = 48 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="8 8 48 48" aria-hidden="true">
  <rect x="8" y="14" width="48" height="42" rx="12" fill="#4A4754" />
  <rect x="8" y="8" width="48" height="40" rx="12" fill="#F4F3F7" />
  <rect x="16" y="18" width="14" height="14" rx="4" fill="#2A2833" />
  <rect x="33" y="19" width="15" height="4" rx="2" fill="#2A2833" />
  <rect x="33" y="26.5" width="10" height="4" rx="2" fill="#2A2833" />
  <circle cx="29" cy="31" r="5" fill="#3DDC97" stroke="#F4F3F7" stroke-width="2.5" />
</svg>
