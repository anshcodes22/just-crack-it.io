<script lang="ts">
  import { Check, Clipboard, GripHorizontal, StickyNote, Trash2, X } from 'lucide-svelte';
  import { handleDragRegionMouseDown } from '../lib/drag';
  import type { AppSettings } from '../lib/types';

  interface Props {
    settings: AppSettings;
    text: string;
    onChangeText: (text: string) => void;
    onCopyText: (text: string) => void;
    onClose: () => void;
    onInputFocusChange: (focused: boolean) => void;
  }

  let {
    settings,
    text,
    onChangeText,
    onCopyText,
    onClose,
    onInputFocusChange,
  }: Props = $props();

  let copied = $state(false);
  let textareaEl = $state<HTMLTextAreaElement | null>(null);

  const surfaceStyle = $derived(
    settings.stealth.opaqueMode
      ? ''
      : `background: rgba(11, 13, 18, ${Math.max(0.35, Math.min(0.98, settings.stealth.opacity)).toFixed(2)});`
  );

  const lineCount = $derived(text ? text.split(/\r?\n/).length : 0);

  function handleCopy() {
    if (!text) return;
    onCopyText(text);
    copied = true;
    setTimeout(() => {
      copied = false;
    }, 1200);
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleKeyDown} />

<div class="w-full h-full p-1">
  <div
    class="hud-surface w-full h-full rounded-2xl flex flex-col overflow-hidden text-slate-100 border border-white/12 shadow-2xl {settings.stealth.opaqueMode ? 'opaque-mode' : ''}"
    style={surfaceStyle}
  >
    <!-- Header -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      onmousedown={handleDragRegionMouseDown}
      class="px-3.5 py-2.5 border-b border-white/10 bg-white/[0.03] flex items-center justify-between gap-2 select-none cursor-grab active:cursor-grabbing shrink-0"
    >
      <div class="flex items-center gap-2 min-w-0 pointer-events-none">
        <GripHorizontal class="w-3.5 h-3.5 text-slate-500 shrink-0" />
        <StickyNote class="w-3.5 h-3.5 text-amber-300 shrink-0" />
        <span class="text-xs font-semibold tracking-wide text-slate-100 truncate">
          Scratch Notepad
        </span>
        <span class="rounded bg-amber-500/15 border border-amber-400/25 px-1.5 py-0.5 text-[9px] font-mono text-amber-200 shrink-0">
          Session Only
        </span>
      </div>

      <div class="flex items-center gap-1 shrink-0">
        <button
          type="button"
          disabled={!text}
          onclick={handleCopy}
          class="rounded-lg px-2 py-1 text-[10px] font-medium text-slate-300 hover:bg-white/10 hover:text-white disabled:opacity-30 transition-colors cursor-pointer inline-flex items-center gap-1"
          title="Copy notes"
        >
          {#if copied}
            <Check class="w-3 h-3 text-emerald-300" />
            <span class="text-emerald-300">Copied</span>
          {:else}
            <Clipboard class="w-3 h-3" />
            <span>Copy</span>
          {/if}
        </button>

        <button
          type="button"
          disabled={!text}
          onclick={() => {
            onChangeText('');
            textareaEl?.focus();
          }}
          class="rounded-lg p-1 text-slate-400 hover:bg-rose-500/20 hover:text-rose-200 disabled:opacity-30 transition-colors cursor-pointer"
          title="Clear notepad"
        >
          <Trash2 class="w-3.5 h-3.5" />
        </button>

        <button
          type="button"
          onclick={onClose}
          class="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white transition-colors cursor-pointer"
          title="Close Scratch Notepad (Ctrl+Alt+N)"
        >
          <X class="w-3.5 h-3.5" />
        </button>
      </div>
    </div>

    <!-- Body -->
    <div class="flex-1 min-h-0 p-3 flex flex-col">
      <textarea
        bind:this={textareaEl}
        value={text}
        oninput={(e) => onChangeText(e.currentTarget.value)}
        onfocus={() => onInputFocusChange(true)}
        onblur={() => onInputFocusChange(false)}
        placeholder="Paste snippets, formulas, test cases, or notes here. Saved until this session ends..."
        class="flex-1 w-full resize-none rounded-xl border border-white/10 bg-black/30 p-3 text-xs leading-relaxed font-mono text-slate-100 placeholder:text-slate-500 outline-none focus:border-amber-400/45 select-text hud-scroll"
      ></textarea>
    </div>

    <!-- Footer -->
    <div class="px-3.5 py-2 border-t border-white/10 bg-black/25 flex items-center justify-between text-[10px] text-slate-400 shrink-0">
      <span class="font-mono">{text.length} chars · {lineCount} lines</span>
      <span>Ctrl+Alt+N · Cleared on exit or panic</span>
    </div>
  </div>
</div>
