import type { FieldError, Problem } from './core';
import { t, type MessageKey } from './i18n';

const LABELS: Record<string, MessageKey> = {
  title: 'field.title',
  clientId: 'field.clientId',
  name: 'field.name',
  details: 'field.details',
  detailsUrl: 'field.detailsUrl',
  state: 'field.state',
  stateUrl: 'field.stateUrl',
  'large.image': 'field.largeImage',
  'large.text': 'field.largeText',
  'large.url': 'field.largeUrl',
  'small.image': 'field.smallImage',
  'small.text': 'field.smallText',
  'small.url': 'field.smallUrl',
  'timer.start': 'field.timerStart',
  'timer.minutes': 'field.timerMinutes',
  'party.id': 'field.partyId',
  'party.size': 'field.partySize',
  'party.max': 'field.partyMax',
  buttons: 'field.buttons',
};

/** The visible name of a field path such as `buttons.1.url`. */
export function fieldLabel(path: string): string {
  const button = /^buttons\.(\d+)\.(label|url)$/.exec(path);
  if (button) {
    const key = button[2] === 'label' ? 'field.buttonLabel' : 'field.buttonUrl';
    return t(key, { n: Number(button[1]) + 1 });
  }
  const key = LABELS[path];
  return key ? t(key) : path;
}

function problemText(field: string, problem: Problem): string {
  switch (problem.kind) {
    case 'length':
      return t('error.length', { min: problem.min, max: problem.max });
    case 'url':
      return t('error.url');
    case 'clientId':
      return t('error.clientId');
    case 'needs':
      // A button needs both halves; the missing one says so.
      return field.startsWith('buttons.')
        ? t('error.buttonPair')
        : t('error.needs', { field: fieldLabel(problem.field) });
    case 'order':
      return t(field.startsWith('party') ? 'error.orderParty' : 'error.orderTime');
    case 'timestamp':
      return t('error.timestamp');
    case 'positive':
      return t('error.positive');
    case 'tooMany':
      return t('error.tooMany', { max: problem.max });
    case 'range':
      return t('error.range', { min: problem.min, max: problem.max });
    case 'future':
      return t('error.future');
  }
}

/** Error texts keyed by field path. The first problem of a field wins. */
export function errorTexts(errors: FieldError[]): Record<string, string> {
  const texts: Record<string, string> = {};
  for (const error of errors) {
    texts[error.field] ??= problemText(error.field, error.problem);
  }
  return texts;
}
