// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import {
  DEFAULT_SHORTCUTS,
  eventToAccelerator,
  formatAccelerator,
  matchesAccelerator,
  resolveShortcut,
} from './shortcuts';

describe('custom shortcuts helpers', () => {
  it('converts keyboard events to Tauri accelerators cleanly', () => {
    expect(
      eventToAccelerator(
        new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, shiftKey: true })
      )
    ).toBe('CommandOrControl+Shift+K');

    expect(
      eventToAccelerator(new KeyboardEvent('keydown', { key: 'F8' }))
    ).toBe('F8');

    expect(
      eventToAccelerator(new KeyboardEvent('keydown', { key: '<', ctrlKey: true, shiftKey: true }))
    ).toBe('CommandOrControl+Shift+Comma');

    // Bare character or modifier-only keys are rejected
    expect(eventToAccelerator(new KeyboardEvent('keydown', { key: 'a' }))).toBeNull();
    expect(eventToAccelerator(new KeyboardEvent('keydown', { key: 'Control', ctrlKey: true }))).toBeNull();
    expect(eventToAccelerator(new KeyboardEvent('keydown', { key: 'Escape', ctrlKey: true }))).toBeNull();
  });

  it('formats accelerators cleanly for display', () => {
    expect(formatAccelerator('CommandOrControl+Shift+S')).toBe('Ctrl+Shift+S');
    expect(formatAccelerator('CommandOrControl+Shift+Comma')).toBe('Ctrl+Shift+<');
    expect(formatAccelerator('CommandOrControl+Comma')).toBe('Ctrl+,');
    expect(formatAccelerator('Alt+R')).toBe('Alt+R');
  });

  it('matches KeyboardEvents against custom accelerators', () => {
    expect(
      matchesAccelerator(
        { key: 'K', code: 'KeyK', ctrlKey: true, metaKey: false, altKey: false, shiftKey: true },
        'CommandOrControl+Shift+K'
      )
    ).toBe(true);

    expect(
      matchesAccelerator(
        { key: '<', code: 'Comma', ctrlKey: true, metaKey: false, altKey: false, shiftKey: true },
        DEFAULT_SHORTCUTS.chat_prev
      )
    ).toBe(true);

    expect(
      matchesAccelerator(
        { key: 'r', code: 'KeyR', ctrlKey: false, metaKey: false, altKey: false, shiftKey: false },
        'Alt+R'
      )
    ).toBe(false);

    expect(
      matchesAccelerator(
        { key: 'T', code: 'KeyT', ctrlKey: true, metaKey: false, altKey: false, shiftKey: true },
        DEFAULT_SHORTCUTS.chat_input
      )
    ).toBe(true);
    expect(
      matchesAccelerator(
        { key: 'c', code: 'KeyC', ctrlKey: true, metaKey: false, altKey: false, shiftKey: true },
        DEFAULT_SHORTCUTS.chat_focus
      )
    ).toBe(true);
    expect(formatAccelerator(DEFAULT_SHORTCUTS.chat_input)).toBe('Ctrl+Shift+T');
    expect(formatAccelerator(DEFAULT_SHORTCUTS.chat_focus)).toBe('Ctrl+Shift+C');
    expect(formatAccelerator(DEFAULT_SHORTCUTS.chat_new)).toBe('Ctrl+Shift+N');
    expect(formatAccelerator(DEFAULT_SHORTCUTS.notepad)).toBe('Ctrl+Alt+N');
    expect(formatAccelerator(DEFAULT_SHORTCUTS.mode_mcq)).toBe('Ctrl+Shift+M');
    expect(formatAccelerator(DEFAULT_SHORTCUTS.mode_coding)).toBe('Ctrl+Shift+P');

    expect(
      matchesAccelerator(
        { key: 'ArrowLeft', code: 'ArrowLeft', ctrlKey: true, metaKey: false, altKey: false, shiftKey: true },
        'CommandOrControl+Shift+Left'
      )
    ).toBe(true);
    expect(
      matchesAccelerator(
        { key: 'ArrowRight', code: 'ArrowRight', ctrlKey: true, metaKey: false, altKey: false, shiftKey: true },
        'CommandOrControl+Shift+Right'
      )
    ).toBe(true);
    expect(
      matchesAccelerator(
        { key: 'N', code: 'KeyN', ctrlKey: true, metaKey: false, altKey: true, shiftKey: false },
        DEFAULT_SHORTCUTS.notepad
      )
    ).toBe(true);
    expect(
      matchesAccelerator(
        { key: 'M', code: 'KeyM', ctrlKey: true, metaKey: false, altKey: false, shiftKey: true },
        DEFAULT_SHORTCUTS.mode_mcq
      )
    ).toBe(true);
    expect(
      matchesAccelerator(
        { key: 'P', code: 'KeyP', ctrlKey: true, metaKey: false, altKey: false, shiftKey: true },
        DEFAULT_SHORTCUTS.mode_coding
      )
    ).toBe(true);

    expect(resolveShortcut({ snap: 'Alt+S' }, 'snap')).toBe('Alt+S');
    expect(resolveShortcut({}, 'snap')).toBe(DEFAULT_SHORTCUTS.snap);
  });
});
