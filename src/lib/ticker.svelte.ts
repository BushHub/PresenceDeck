import { createSubscriber } from 'svelte/reactivity';

let now = Date.now();

// One timer for the whole window, running only while something on screen
// reads the time and the window has focus: a repaint every second costs
// about a percent of CPU in WebView2. Clocks catch up as soon as the window
// is focused again. The timer fires right after each whole second, so
// every clock on screen changes in the same frame.
const subscribe = createSubscriber((update) => {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const tick = (): void => {
    now = Date.now();
    update();
  };
  const next = (): void => {
    timer = setTimeout(
      () => {
        tick();
        next();
      },
      1000 - (Date.now() % 1000) + 5,
    );
  };
  const resume = (): void => {
    if (timer === undefined && document.hasFocus() && !document.hidden) {
      tick();
      next();
    }
  };
  const pause = (): void => {
    clearTimeout(timer);
    timer = undefined;
  };
  const onVisibility = (): void => {
    if (document.hidden) {
      pause();
    } else {
      resume();
    }
  };
  now = Date.now();
  resume();
  window.addEventListener('focus', resume);
  window.addEventListener('blur', pause);
  document.addEventListener('visibilitychange', onVisibility);
  return () => {
    pause();
    window.removeEventListener('focus', resume);
    window.removeEventListener('blur', pause);
    document.removeEventListener('visibilitychange', onVisibility);
  };
});

/** The current time in milliseconds, updated once a second while read. */
export const clockNow = {
  get now(): number {
    subscribe();
    return now;
  },
};
