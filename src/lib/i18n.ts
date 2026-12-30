import en from '../../locales/en.json';
import ru from '../../locales/ru.json';

export type Messages = typeof en;
export type MessageKey = keyof Messages;
export type Locale = 'en' | 'ru';

// Typing ru as Messages makes the type check fail when a key is missing.
const dictionaries: Record<Locale, Messages> = { en, ru };

let current: Messages = en;
let currentLocale: Locale = 'en';

export function setLocale(locale: Locale): void {
  current = dictionaries[locale];
  currentLocale = locale;
  document.documentElement.lang = locale;
}

/** The language of the interface, for dates and numbers. */
export function getLocale(): Locale {
  return currentLocale;
}

/** Returns the text for a key, with `{name}` placeholders filled from params. */
export function t(key: MessageKey, params: Record<string, string | number> = {}): string {
  return current[key].replace(/\{(\w+)\}/g, (match, name: string) => {
    const value = params[name];
    return value === undefined ? match : String(value);
  });
}
