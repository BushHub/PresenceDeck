import { createSubscriber } from 'svelte/reactivity';

let now = Date.now();

// One timer for the whole window, running only while something on screen
// reads the time. It fires right after each whole second, so every clock
// on screen changes in the same frame.
const subscribe = createSubscriber((update) => {
  let timer: ReturnType<typeof setTimeout>;
  const next = (): void => {
    timer = setTimeout(
      () => {
        now = Date.now();
        update();
        next();
      },
      1000 - (Date.now() % 1000) + 5,
    );
  };
  now = Date.now();
  next();
  return () => {
    clearTimeout(timer);
  };
});

/** The current time in milliseconds, updated once a second while read. */
export const clockNow = {
  get now(): number {
    subscribe();
    return now;
  },
};
