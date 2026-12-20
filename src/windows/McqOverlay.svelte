<script lang="ts">
  import { handleDragRegionMouseDown } from '../lib/drag';
  import type { ModeOutputPayload } from '../lib/types';

  interface Props {
    output: ModeOutputPayload;
  }

  let { output }: Props = $props();

  const STORAGE_KEY = 'crackit:mcq-text-color';

  function loadInitialColor(): 'black' | 'white' {
    try {
      const saved = window.localStorage.getItem(STORAGE_KEY);
      if (saved === 'white' || saved === 'black') return saved;
    } catch {
      // Ignore storage errors outside standard webview context
    }
    return 'black';
  }

  let textColor = $state<'black' | 'white'>(
    typeof window !== 'undefined' ? loadInitialColor() : 'black'
  );

  function toggleTextColor() {
    textColor = textColor === 'black' ? 'white' : 'black';
    try {
      window.localStorage.setItem(STORAGE_KEY, textColor);
    } catch {
      // Ignore storage errors
    }
  }

  const displayText = $derived(
    output.loading
      ? '...'
      : output.error
        ? '!'
        : output.text.trim()
  );

  const colorHex = $derived(textColor === 'black' ? '#000000' : '#FFFFFF');
  const toggleTitle = $derived(
    output.error
      ? `${output.error} — click to switch text color (${textColor})`
      : `Switch text to ${textColor === 'black' ? 'white' : 'black'}`
  );
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  onmousedown={handleDragRegionMouseDown}
  class="w-full h-full relative flex items-center justify-center bg-transparent select-none overflow-hidden px-1"
>
  <button
    type="button"
    data-no-drag
    data-testid="mcq-color-toggle"
    onclick={toggleTextColor}
    title={toggleTitle}
    aria-label={toggleTitle}
    class="absolute top-1 right-1 w-3.5 h-3.5 rounded-full flex items-center justify-center transition-opacity opacity-55 hover:opacity-100"
    style="border: 1px solid {textColor === 'black' ? 'rgba(0,0,0,0.45)' : 'rgba(255,255,255,0.55)'}; background: {textColor === 'black' ? '#000000' : '#FFFFFF'};"
  ></button>

  <span
    data-testid="mcq-answer"
    class="font-bold leading-none text-center tracking-tight whitespace-pre-wrap break-words max-w-full"
    style="color: {colorHex}; font-size: {displayText.length > 4 ? '14px' : '22px'};"
    title={output.error ?? undefined}
  >
    {displayText}
  </span>
</div>
