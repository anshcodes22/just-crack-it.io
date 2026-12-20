export type ShortcutActionId =
  | 'snap'
  | 'snip'
  | 'visibility'
  | 'click_through'
  | 'mic_toggle'
  | 'chat_focus'
  | 'chat_input'
  | 'chat_new'
  | 'chat_prev'
  | 'chat_next'
  | 'notepad'
  | 'mode_mcq'
  | 'mode_coding'
  | 'settings'
  | 'panic';

export interface ShortcutActionMeta {
  id: ShortcutActionId;
  action: string;
  defaultAccelerator: string;
}

export const SHORTCUT_ACTIONS: readonly ShortcutActionMeta[] = [
  { id: 'snap', action: 'Snap full screen & solve', defaultAccelerator: 'CommandOrControl+Shift+S' },
  { id: 'snip', action: 'Snip screen area & solve', defaultAccelerator: 'CommandOrControl+Shift+A' },
  { id: 'visibility', action: 'Hide / show CrackIt', defaultAccelerator: 'CommandOrControl+Shift+V' },
  { id: 'click_through', action: 'Click through overlay toggle', defaultAccelerator: 'Alt+A' },
  { id: 'mic_toggle', action: 'Start / stop voice listening', defaultAccelerator: 'Alt+R' },
  { id: 'chat_focus', action: 'Open / close Chat box', defaultAccelerator: 'CommandOrControl+Shift+C' },
  { id: 'chat_input', action: 'Select chat text box', defaultAccelerator: 'CommandOrControl+Shift+T' },
  { id: 'chat_new', action: 'Create new chat tab', defaultAccelerator: 'CommandOrControl+Shift+N' },
  { id: 'chat_prev', action: 'Previous chat tab', defaultAccelerator: 'CommandOrControl+Shift+Comma' },
  { id: 'chat_next', action: 'Next chat tab', defaultAccelerator: 'CommandOrControl+Shift+Period' },
  { id: 'notepad', action: 'Open / close Scratch Notepad', defaultAccelerator: 'CommandOrControl+Alt+N' },
  { id: 'mode_mcq', action: 'Toggle MCQ mode (option only)', defaultAccelerator: 'CommandOrControl+Shift+M' },
  { id: 'mode_coding', action: 'Toggle Coding mode (code only)', defaultAccelerator: 'CommandOrControl+Shift+P' },
  { id: 'settings', action: 'Open / close Settings', defaultAccelerator: 'CommandOrControl+Comma' },
  { id: 'panic', action: 'Hide everything & clear session', defaultAccelerator: 'CommandOrControl+Alt+Q' },
];

export const DEFAULT_SHORTCUTS: Record<ShortcutActionId, string> = {
  snap: 'CommandOrControl+Shift+S',
  snip: 'CommandOrControl+Shift+A',
  visibility: 'CommandOrControl+Shift+V',
  click_through: 'Alt+A',
  mic_toggle: 'Alt+R',
  chat_focus: 'CommandOrControl+Shift+C',
  chat_input: 'CommandOrControl+Shift+T',
  chat_new: 'CommandOrControl+Shift+N',
  chat_prev: 'CommandOrControl+Shift+Comma',
  chat_next: 'CommandOrControl+Shift+Period',
  notepad: 'CommandOrControl+Alt+N',
  mode_mcq: 'CommandOrControl+Shift+M',
  mode_coding: 'CommandOrControl+Shift+P',
  settings: 'CommandOrControl+Comma',
  panic: 'CommandOrControl+Alt+Q',
};

const MODIFIER_KEYS = new Set(['Control', 'Shift', 'Alt', 'Meta', 'OS', 'Super']);

const SPECIAL_KEY_MAP: Record<string, string> = {
  ',': 'Comma',
  '<': 'Comma',
  '.': 'Period',
  '>': 'Period',
  ' ': 'Space',
  Spacebar: 'Space',
  '-': 'Minus',
  '_': 'Minus',
  '=': 'Equal',
  '+': 'Equal',
  '/': 'Slash',
  '?': 'Slash',
  '[': 'BracketLeft',
  '{': 'BracketLeft',
  ']': 'BracketRight',
  '}': 'BracketRight',
  '\\': 'Backslash',
  '|': 'Backslash',
  ';': 'Semicolon',
  ':': 'Semicolon',
  "'": 'Quote',
  '"': 'Quote',
  '`': 'Backquote',
  '~': 'Backquote',
  ArrowUp: 'Up',
  ArrowDown: 'Down',
  ArrowLeft: 'Left',
  ArrowRight: 'Right',
  Enter: 'Enter',
  Tab: 'Tab',
  Backspace: 'Backspace',
  Delete: 'Delete',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
};

function normalizeKeyToken(e: KeyboardEvent): string | null {
  const key = e.key;
  if (!key || MODIFIER_KEYS.has(key) || key === 'Escape') {
    return null;
  }

  if (SPECIAL_KEY_MAP[key]) {
    return SPECIAL_KEY_MAP[key];
  }
  if (/^F([1-9]|1[0-2])$/i.test(key)) {
    return key.toUpperCase();
  }
  if (key.length === 1 && /^[a-z0-9]$/i.test(key)) {
    return key.toUpperCase();
  }

  // Fallback to physical code when Alt/Ctrl shifts characters on some layouts
  if (e.code?.startsWith('Key') && e.code.length === 4) {
    return e.code.slice(3).toUpperCase();
  }
  if (e.code?.startsWith('Digit') && e.code.length === 6) {
    return e.code.slice(5);
  }
  if (e.code === 'Comma') return 'Comma';
  if (e.code === 'Period') return 'Period';
  return null;
}

/**
 * Converts a keyboard press event into a Tauri global-shortcut accelerator string.
 * Returns null if the press is modifier-only, Escape, or an unmodified non-function key.
 */
export function eventToAccelerator(e: KeyboardEvent): string | null {
  const keyToken = normalizeKeyToken(e);
  if (!keyToken) return null;

  const isFunctionKey = /^F([1-9]|1[0-2])$/.test(keyToken);
  const hasPrimaryModifier = e.ctrlKey || e.metaKey || e.altKey;
  if (!hasPrimaryModifier && !isFunctionKey) {
    return null;
  }

  const parts: string[] = [];
  if (e.ctrlKey || e.metaKey) parts.push('CommandOrControl');
  if (e.altKey) parts.push('Alt');
  if (e.shiftKey) parts.push('Shift');
  parts.push(keyToken);
  return parts.join('+');
}

/**
 * Formats a stored Tauri accelerator for compact display in the UI.
 */
export function formatAccelerator(accelerator: string): string {
  if (!accelerator) return 'Unset';
  const parts = accelerator.split('+').map((p) => p.trim()).filter(Boolean);
  const hasShift = parts.includes('Shift');

  return parts
    .map((part) => {
      if (part === 'CommandOrControl' || part === 'Control' || part === 'Ctrl') return 'Ctrl';
      if (part === 'Comma') return hasShift ? '<' : ',';
      if (part === 'Period') return hasShift ? '>' : '.';
      if (part === 'Backquote') return '`';
      if (part === 'BracketLeft') return '[';
      if (part === 'BracketRight') return ']';
      return part;
    })
    .join('+');
}

/**
 * Returns true if the given KeyboardEvent matches a configured Tauri accelerator.
 */
export function matchesAccelerator(
  e: Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>,
  accelerator: string | undefined
): boolean {
  if (!accelerator) return false;
  const parts = accelerator.split('+').map((p) => p.trim()).filter(Boolean);
  if (parts.length === 0) return false;

  const keyToken = parts[parts.length - 1];
  const mods = new Set(parts.slice(0, -1));

  const wantCtrl = mods.has('CommandOrControl') || mods.has('Control') || mods.has('Ctrl');
  const wantAlt = mods.has('Alt');
  const wantShift = mods.has('Shift');

  if ((e.ctrlKey || e.metaKey) !== wantCtrl) return false;
  if (e.altKey !== wantAlt) return false;
  if (e.shiftKey !== wantShift) return false;

  const key = e.key ?? '';
  const code = e.code ?? '';

  if (keyToken === 'Comma') {
    return key === ',' || key === '<' || code === 'Comma';
  }
  if (keyToken === 'Period') {
    return key === '.' || key === '>' || code === 'Period';
  }
  if (keyToken === 'Space') {
    return key === ' ' || code === 'Space';
  }
  if (keyToken === 'Left' || keyToken === 'ArrowLeft') {
    return key === 'ArrowLeft' || key === 'Left' || code === 'ArrowLeft';
  }
  if (keyToken === 'Right' || keyToken === 'ArrowRight') {
    return key === 'ArrowRight' || key === 'Right' || code === 'ArrowRight';
  }
  if (keyToken === 'Up' || keyToken === 'ArrowUp') {
    return key === 'ArrowUp' || key === 'Up' || code === 'ArrowUp';
  }
  if (keyToken === 'Down' || keyToken === 'ArrowDown') {
    return key === 'ArrowDown' || key === 'Down' || code === 'ArrowDown';
  }
  if (/^[A-Z]$/.test(keyToken)) {
    return key.toUpperCase() === keyToken || code === `Key${keyToken}`;
  }
  if (/^[0-9]$/.test(keyToken)) {
    return key === keyToken || code === `Digit${keyToken}`;
  }
  if (/^F([1-9]|1[0-2])$/.test(keyToken)) {
    return key.toUpperCase() === keyToken;
  }
  return key.toLowerCase() === keyToken.toLowerCase();
}

export function resolveShortcut(
  shortcuts: Record<string, string> | undefined,
  actionId: ShortcutActionId
): string {
  const custom = shortcuts?.[actionId]?.trim();
  return custom || DEFAULT_SHORTCUTS[actionId];
}
