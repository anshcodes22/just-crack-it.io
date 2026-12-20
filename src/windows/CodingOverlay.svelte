<script lang="ts">
  import { handleDragRegionMouseDown } from '../lib/drag';
  import type { ModeOutputPayload } from '../lib/types';

  interface Props {
    output: ModeOutputPayload;
  }

  let { output }: Props = $props();

  const STORAGE_KEY = 'crackit:coding-text-color';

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

  const colorHex = $derived(textColor === 'black' ? '#000000' : '#FFFFFF');
  const subtleColor = $derived(
    textColor === 'black' ? 'rgba(0, 0, 0, 0.55)' : 'rgba(255, 255, 255, 0.65)'
  );
  const toggleBorder = $derived(
    textColor === 'black' ? 'rgba(0, 0, 0, 0.35)' : 'rgba(255, 255, 255, 0.45)'
  );
</script>

<div class="w-full h-full flex flex-col bg-transparent overflow-hidden">
  <!-- Minimal draggable top strip with only the Black/White text toggle -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    onmousedown={handleDragRegionMouseDown}
    class="w-full h-5 shrink-0 flex items-center justify-end px-1.5 bg-transparent select-none"
  >
    <button
      type="button"
      data-no-drag
      data-testid="coding-color-toggle"
      onclick={toggleTextColor}
      title="Switch text to {textColor === 'black' ? 'white' : 'black'}"
      aria-label="Switch text to {textColor === 'black' ? 'white' : 'black'}"
      class="px-1.5 py-0 rounded-full text-[9px] font-mono leading-[14px] inline-flex items-center gap-1 transition-opacity opacity-65 hover:opacity-100 bg-transparent"
      style="color: {colorHex}; border: 1px solid {toggleBorder};"
    >
      <span
        class="inline-block w-1.5 h-1.5 rounded-full"
        style="background: {colorHex}; border: 1px solid {subtleColor};"
      ></span>
      <span>{textColor === 'black' ? 'B' : 'W'}</span>
    </button>
  </div>

  <!-- Fully transparent wrapped code area -->
  <div
    class="flex-1 min-h-0 w-full overflow-y-auto overflow-x-hidden px-2 pb-2 bg-transparent coding-scroll {textColor === 'black' ? 'coding-scroll-dark' : 'coding-scroll-light'}"
  >
    {#if output.error}
      <pre
        data-testid="coding-error"
        class="m-0 font-mono-tech text-[11px] leading-[1.35] coding-wrap select-text"
        style="color: {colorHex};"
      >{output.error}</pre>
    {:else if output.text}
      <pre
        data-testid="coding-answer"
        class="m-0 font-mono-tech text-[11.5px] leading-[1.38] coding-wrap select-text"
        style="color: {colorHex};"
      >{output.text}</pre>
    {:else if output.loading}
      <pre
        class="m-0 font-mono-tech text-[11.5px] leading-[1.38] coding-wrap"
        style="color: {subtleColor};"
      >...</pre>
    {/if}
  </div>
</div>

<style>
  .coding-wrap {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    word-break: break-word;
    max-width: 100%;
  }

  .coding-scroll {
    scrollbar-width: thin;
  }

  .coding-scroll::-webkit-scrollbar {
    width: 4px;
  }

  .coding-scroll::-webkit-scrollbar-track {
    background: transparent;
  }

  .coding-scroll-dark {
    scrollbar-color: rgba(0, 0, 0, 0.25) transparent;
  }

  .coding-scroll-dark::-webkit-scrollbar-thumb {
    background: rgba(0, 0, 0, 0.25);
    border-radius: 9999px;
  }

  .coding-scroll-light {
    scrollbar-color: rgba(255, 255, 255, 0.28) transparent;
  }

  .coding-scroll-light::-webkit-scrollbar-thumb {
    background: rgba(255, 255, 255, 0.28);
    border-radius: 9999px;
  }
</style>
