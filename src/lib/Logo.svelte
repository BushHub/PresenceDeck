<!-- The app icon: a dark keycap with the activity legend, lit green from below. -->
<script lang="ts">
  let { size = 48 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 256 256" aria-hidden="true">
  <defs>
    <radialGradient
      id="logo-halo"
      cx="0"
      cy="0"
      r="1"
      gradientUnits="userSpaceOnUse"
      gradientTransform="translate(128 210) scale(124 42)"
    >
      <stop offset="0" stop-color="#3DDC97" stop-opacity=".7" />
      <stop offset=".5" stop-color="#3DDC97" stop-opacity=".24" />
      <stop offset="1" stop-color="#3DDC97" stop-opacity="0" />
    </radialGradient>
  </defs>
  <ellipse cx="128" cy="210" rx="124" ry="42" fill="url(#logo-halo)" />
  <g transform="translate(128 118) scale(.94) translate(-128 -126)">
    <rect x="28" y="44" width="200" height="184" rx="52" fill="#3DDC97" />
    <rect
      x="28"
      y="24"
      width="200"
      height="172"
      rx="52"
      fill="#2A2833"
      stroke="#3B3946"
      stroke-width="4"
    />
    <rect x="67" y="50" width="100" height="100" rx="26" fill="#F4F3F7" />
    <circle cx="165" cy="146" r="36" fill="#2A2833" />
    <circle cx="165" cy="146" r="24" fill="#3DDC97" />
  </g>
</svg>
