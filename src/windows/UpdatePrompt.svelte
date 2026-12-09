<script lang="ts">
  import {
    AlertCircle,
    ArrowRight,
    CheckCircle2,
    Download,
    ExternalLink,
    GripHorizontal,
    Loader2,
    Sparkles,
    X,
  } from 'lucide-svelte';
  import { handleDragRegionMouseDown } from '../lib/drag';
  import type { UpdateDownloadProgress, UpdateInfo } from '../lib/types';

  interface Props {
    update: UpdateInfo | null;
    progress?: UpdateDownloadProgress | null;
    installing?: boolean;
    statusMessage?: string | null;
    errorMessage?: string | null;
    onUpdateNow: () => void;
    onLater: () => void;
    onOpenUrl?: (url: string) => void;
  }

  let {
    update,
    progress = null,
    installing = false,
    statusMessage = null,
    errorMessage = null,
    onUpdateNow,
    onLater,
    onOpenUrl,
  }: Props = $props();

  function formatSize(bytes: number | null | undefined): string {
    if (!bytes || bytes <= 0) return '';
    const mb = bytes / (1024 * 1024);
    return `${mb.toFixed(1)} MB`;
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape' && !installing) {
      e.preventDefault();
      onLater();
    }
  }
</script>

<svelte:window onkeydown={handleKeyDown} />

<div class="w-full h-full p-2">
  <div
    class="hud-surface opaque-mode w-full h-full rounded-2xl flex flex-col overflow-hidden text-slate-100 border border-emerald-400/25 shadow-2xl"
  >
    <!-- Header -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      onmousedown={handleDragRegionMouseDown}
      class="px-4 py-3 border-b border-white/10 bg-white/[0.03] flex items-center justify-between gap-2 select-none cursor-grab active:cursor-grabbing shrink-0"
    >
      <div class="flex items-center gap-2 min-w-0 pointer-events-none">
        <GripHorizontal class="w-3.5 h-3.5 text-slate-500 shrink-0" />
        <Sparkles class="w-3.5 h-3.5 text-emerald-400 shrink-0" />
        <span class="text-xs font-semibold tracking-wide uppercase text-slate-100">
          Update Available
        </span>
      </div>
      <button
        type="button"
        disabled={installing}
        onclick={onLater}
        class="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white disabled:opacity-40 transition-colors cursor-pointer"
        title="Remind me on next launch"
      >
        <X class="w-4 h-4" />
      </button>
    </div>

    <!-- Body -->
    <div class="flex-1 min-h-0 overflow-y-auto hud-scroll p-4 space-y-3 text-xs">
      {#if update}
        <div class="rounded-xl border border-emerald-400/25 bg-emerald-500/10 p-3 flex items-center justify-between gap-3 flex-wrap">
          <div>
            <div class="text-[11px] font-semibold text-white">
              {update.releaseName || `CrackIt v${update.latestVersion}`}
            </div>
            <div class="flex items-center gap-1.5 text-[11px] font-mono text-slate-300 mt-1">
              <span class="rounded bg-white/10 px-1.5 py-0.5 text-slate-300">
                v{update.currentVersion}
              </span>
              <ArrowRight class="w-3 h-3 text-emerald-300" />
              <span class="rounded bg-emerald-500/25 border border-emerald-400/35 px-1.5 py-0.5 text-emerald-200 font-semibold">
                v{update.latestVersion}
              </span>
              {#if update.assetSizeBytes}
                <span class="text-slate-400">· {formatSize(update.assetSizeBytes)}</span>
              {/if}
            </div>
          </div>

          <button
            type="button"
            onclick={() => onOpenUrl?.(update.releaseUrl)}
            class="inline-flex items-center gap-1 rounded-lg border border-white/15 bg-black/30 hover:bg-black/50 px-2.5 py-1 text-[10px] font-mono text-slate-200 transition-colors cursor-pointer"
          >
            <span>GitHub</span>
            <ExternalLink class="w-3 h-3" />
          </button>
        </div>

        {#if update.releaseNotes?.trim()}
          <div class="rounded-xl border border-white/10 bg-black/30 p-3 space-y-1">
            <div class="text-[10px] font-semibold uppercase tracking-wider text-slate-400">
              Release Notes
            </div>
            <div class="text-[11px] text-slate-300 leading-relaxed whitespace-pre-wrap select-text max-h-32 overflow-y-auto hud-scroll">
              {update.releaseNotes.trim()}
            </div>
          </div>
        {/if}

        {#if progress}
          <div class="rounded-xl border border-white/10 bg-white/[0.04] p-3 space-y-2">
            <div class="flex items-center justify-between text-[11px]">
              <span class="inline-flex items-center gap-1.5 text-emerald-200 font-medium">
                <Loader2 class="w-3.5 h-3.5 animate-spin" />
                {progress.message}
              </span>
              <span class="font-mono text-emerald-300">{progress.percent}%</span>
            </div>
            <div class="h-1.5 w-full rounded-full bg-white/10 overflow-hidden">
              <div
                class="h-full rounded-full bg-emerald-400 transition-all duration-150"
                style={`width: ${progress.percent}%`}
              ></div>
            </div>
          </div>
        {/if}

        {#if statusMessage}
          <div class="rounded-xl border border-emerald-400/30 bg-emerald-500/15 px-3 py-2 text-[11px] text-emerald-200 flex items-center gap-2">
            <CheckCircle2 class="w-3.5 h-3.5 shrink-0" />
            <span>{statusMessage}</span>
          </div>
        {/if}

        {#if errorMessage}
          <div class="rounded-xl border border-rose-400/30 bg-rose-500/15 px-3 py-2 text-[11px] text-rose-200 flex items-start gap-2">
            <AlertCircle class="w-3.5 h-3.5 shrink-0 mt-0.5" />
            <span class="break-words">{errorMessage}</span>
          </div>
        {/if}
      {:else}
        <div class="py-8 text-center text-slate-400 text-xs">
          Checking GitHub for the latest release...
        </div>
      {/if}
    </div>

    <!-- Footer Actions -->
    <div class="px-4 py-3 border-t border-white/10 bg-black/25 flex items-center justify-between gap-2 shrink-0">
      <button
        type="button"
        disabled={installing}
        onclick={onLater}
        class="rounded-lg bg-white/10 hover:bg-white/20 disabled:opacity-40 px-3.5 py-1.5 text-[11px] font-medium text-slate-200 transition-colors cursor-pointer"
      >
        Later
      </button>

      {#if update?.downloadUrl}
        <button
          type="button"
          disabled={installing}
          onclick={onUpdateNow}
          class="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 px-4 py-1.5 text-[11px] font-semibold text-slate-950 transition-colors cursor-pointer"
        >
          {#if installing}
            <Loader2 class="w-3.5 h-3.5 animate-spin" />
            <span>Updating...</span>
          {:else}
            <Download class="w-3.5 h-3.5" />
            <span>Update Now</span>
          {/if}
        </button>
      {:else if update}
        <button
          type="button"
          onclick={() => onOpenUrl?.(update.releaseUrl)}
          class="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 px-4 py-1.5 text-[11px] font-semibold text-slate-950 transition-colors cursor-pointer"
        >
          <ExternalLink class="w-3.5 h-3.5" />
          <span>Download Release</span>
        </button>
      {/if}
    </div>
  </div>
</div>
