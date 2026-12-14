// A value of a setting as a person reads it, in the language shown: the settings and the import of a
// file of settings say it alike. An enum value that is no word for a person has its words here.
import { LANGUAGE_LIST, t } from './i18n.js';

const ENUM_WORD_LIST = [['everyday', 'Everyday'], ['precise', 'Precise'], ['instant', 'At once'], ['ready', 'After adjusting'], ['wrap', 'Lines broken'], ['scale', 'Letters scaled']];

export function valueWordOf(key, value) {
  if (key === 'app.language') return t(LANGUAGE_LIST.find((language) => language.id === value)?.label ?? String(value));
  if (value === true) return t('On');
  if (value === false) return t('Off');
  if (value === undefined || value === null) return '—';
  if (value === '') return t('(empty)');
  const word = ENUM_WORD_LIST.find(([one]) => one === value)?.[1];
  return word ? t(word) : String(value);
}
