<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import {
    ArrowRight,
    AudioLines,
    Check,
    CheckCircle2,
    Cpu,
    Download,
    ExternalLink,
    EyeOff,
    GripHorizontal,
    Keyboard,
    KeyRound,
    Mic,
    Shield,
    Star,
  } from 'lucide-svelte';
  import { handleDragRegionMouseDown } from '../lib/drag';
  import { clonePlain } from '../lib/clone';
  import { formatAccelerator, resolveShortcut } from '../lib/shortcuts';
  import crackitLogo from '../assets/crackit-logo.png';
  import type { AppSettings, GitHubRepoStats, LlmProviderId, StealthStatus } from '../lib/types';

  interface Props {
    settings: AppSettings;
    stealth: StealthStatus;
    apiKeysConfigured?: Record<string, boolean>;
    githubStats?: GitHubRepoStats | null;
    resetTick?: number;
    skipLoader?: boolean;
    onSaveKey?: (provider: string, key: string) => void;
    onVerifyKey?: (provider: LlmProviderId, key?: string) => Promise<string>;
    onOpenUrl?: (url: string) => void;
    onFinish: (next: AppSettings) => void;
  }

  let {
    settings,
    stealth,
    apiKeysConfigured = {},
    githubStats = null,
    resetTick = 0,
    skipLoader = false,
    onSaveKey,
    onVerifyKey,
    onOpenUrl,
    onFinish,
  }: Props = $props();

  let showLoader = $state(untrack(() => !skipLoader));
  let loadProgress = $state(0);
  let step = $state(1);
  let draft = $state<AppSettings>(untrack(() => clonePlain(settings)));
  let apiKeyDraft = $state('');
  let keySavedNotice = $state<string | null>(null);
  let verifyState = $state<{ ok: boolean; msg: string } | null>(null);
  let verifying = $state(false);
  let loaderInterval: ReturnType<typeof setInterval> | null = null;
  let loaderDoneTimer: ReturnType<typeof setTimeout> | null = null;
  let handledResetTick = 0;
  let particleCanvas = $state<HTMLCanvasElement | null>(null);
  let rafId: number | null = null;

  const isWindows =
    typeof navigator !== 'undefined' && /Windows/i.test(navigator.userAgent ?? '');
  const credentialStoreName = isWindows
    ? 'Windows Credential Manager'
    : 'Local Secret Store (~/.config/dev.opencluely.app)';

  const activeProvider = $derived(
    (draft.routes.find((r) => r.enabled)?.provider ?? 'gemini') as LlmProviderId
  );

  const stepsMeta = [
    { id: 1, code: 'A', label: 'PRIVACY' },
    { id: 2, code: 'B', label: 'ENGINE' },
    { id: 3, code: 'C', label: 'LAUNCH' },
  ];

  interface ParticleSeed {
    t: number;
    ringOffset: number;
    angle: number;
    radiusBias: number;
    size: number;
    alpha: number;
    twinkle: number;
  }

  function buildParticles(count: number): ParticleSeed[] {
    let seed = 133742;
    const rand = () => {
      seed = (seed * 1664525 + 1013904223) >>> 0;
      return seed / 4294967296;
    };
    const items: ParticleSeed[] = [];
    for (let i = 0; i < count; i++) {
      items.push({
        t: rand(),
        ringOffset: (rand() - 0.5) * 2,
        angle: rand() * Math.PI * 2,
        radiusBias: Math.pow(rand(), 0.42),
        size: 0.65 + rand() * 1.15,
        alpha: 0.16 + rand() * 0.52,
        twinkle: rand() * Math.PI * 2,
      });
    }
    return items;
  }

  function startParticleField() {
    const canvas = particleCanvas;
    if (!canvas) return;
    let ctx: CanvasRenderingContext2D | null = null;
    try {
      ctx = canvas.getContext('2d');
    } catch {
      ctx = null;
    }
    if (!ctx) return;

    const particles = buildParticles(520);
    let morph = showLoader ? 0 : 1;
    let t = 0;

    const renderFrame = () => {
      const targetMorph = showLoader ? 0 : 1;
      morph += (targetMorph - morph) * 0.06;
      t += 0.0085;

      const rect = canvas.getBoundingClientRect();
      const width = Math.max(320, Math.floor(rect.width || 720));
      const height = Math.max(240, Math.floor(rect.height || 540));
      const dpr = Math.min(window.devicePixelRatio || 1, 2);

      if (canvas.width !== width * dpr || canvas.height !== height * dpr) {
        canvas.width = width * dpr;
        canvas.height = height * dpr;
      }

      ctx!.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx!.clearRect(0, 0, width, height);

      const cx = width * 0.5;
      const cy = height * 0.5;
      const ringRadius = Math.min(width, height) * 0.37;

      for (const p of particles) {
        // Sphere/torus orbit target (Loader view)
        const theta = p.angle + t * 0.25;
        const rOrbit = ringRadius * (0.58 + p.radiusBias * 0.48);
        const sx = cx + Math.cos(theta) * rOrbit;
        const sy = cy + Math.sin(theta) * rOrbit * 0.92;

        // Twisted Lissajous wave ribbon target (Setup steps)
        const wx = p.t * (width + 80) - 40;
        const phase = p.t * Math.PI * 3.1 + t * 0.9;
        const ribbonSpread = Math.sin(phase) * (height * 0.22);
        const strand = p.ringOffset * (16 + Math.abs(Math.cos(phase * 0.7)) * 38);
        const wy = cy + ribbonSpread * 0.75 + strand - (p.t - 0.5) * height * 0.18;

        const px = sx * (1 - morph) + wx * morph;
        const py = sy * (1 - morph) + wy * morph;
        const pulse = 0.75 + 0.25 * Math.sin(t * 2.2 + p.twinkle);
        const opacity = p.alpha * pulse * (0.65 + 0.35 * (1 - morph * 0.25));

        ctx!.fillStyle = `rgba(222, 218, 204, ${opacity.toFixed(3)})`;
        ctx!.fillRect(px, py, p.size, p.size);
      }

      rafId = window.requestAnimationFrame(renderFrame);
    };

    rafId = window.requestAnimationFrame(renderFrame);
  }

  function clearLoaderTimers() {
    if (loaderInterval) {
      clearInterval(loaderInterval);
      loaderInterval = null;
    }
    if (loaderDoneTimer) {
      clearTimeout(loaderDoneTimer);
      loaderDoneTimer = null;
    }
  }

  function startLoaderSequence() {
    clearLoaderTimers();
    if (skipLoader) {
      showLoader = false;
      loadProgress = 100;
      return;
    }
    showLoader = true;
    loadProgress = 12;
    loaderInterval = setInterval(() => {
      loadProgress = Math.min(96, loadProgress + 14);
    }, 150);
    loaderDoneTimer = setTimeout(() => {
      loadProgress = 100;
      clearLoaderTimers();
      showLoader = false;
    }, 1150);
  }

  onMount(() => {
    startLoaderSequence();
    startParticleField();
  });

  onDestroy(() => {
    clearLoaderTimers();
    if (rafId !== null && typeof window !== 'undefined') {
      window.cancelAnimationFrame(rafId);
      rafId = null;
    }
  });

  $effect(() => {
    if (resetTick > handledResetTick) {
      handledResetTick = resetTick;
      step = 1;
      draft = clonePlain(settings);
      apiKeyDraft = '';
      keySavedNotice = null;
      verifyState = null;
      startLoaderSequence();
    }
  });

  function skipIntroLoader() {
    clearLoaderTimers();
    loadProgress = 100;
    showLoader = false;
  }

  function saveInlineKey() {
    const trimmed = apiKeyDraft.trim();
    if (!trimmed || !onSaveKey) return;
    onSaveKey(activeProvider, trimmed);
    apiKeyDraft = '';
    verifyState = null;
    keySavedNotice = `Saved ${activeProvider.toUpperCase()} key to ${credentialStoreName}`;
    setTimeout(() => {
      keySavedNotice = null;
    }, 3000);
  }

  async function testInlineKey() {
    if (!onVerifyKey) return;
    const targetProvider = activeProvider;
    const typed = apiKeyDraft.trim() || undefined;
    verifying = true;
    verifyState = null;
    try {
      const msg = await onVerifyKey(targetProvider, typed);
      if (typed && onSaveKey) {
        onSaveKey(targetProvider, typed);
        if (activeProvider === targetProvider) {
          apiKeyDraft = '';
        }
      }
      if (activeProvider === targetProvider) {
        verifyState = { ok: true, msg };
      }
    } catch (err) {
      if (activeProvider === targetProvider) {
        verifyState = { ok: false, msg: err instanceof Error ? err.message : String(err) };
      }
    } finally {
      verifying = false;
    }
  }

  function finish() {
    draft.onboardingCompleted = true;
    onFinish(clonePlain(draft));
  }
</script>

<div class="w-full h-full p-2">
  <div
    class="hud-surface opaque-mode obsidian-surface relative w-full h-full rounded-2xl overflow-hidden flex flex-col justify-between text-[#e6e3da] border border-[#e6e3da]/15 shadow-2xl"
  >
    <!-- Film-grain & animated particle field background -->
    <div class="pointer-events-none absolute inset-0 obsidian-grain opacity-45"></div>
    <canvas
      bind:this={particleCanvas}
      class="pointer-events-none absolute inset-0 w-full h-full opacity-90"
      aria-hidden="true"
    ></canvas>

    <!-- Subtle reticle telemetry accents -->
    <div
      class="pointer-events-none hidden sm:flex absolute top-16 left-6 items-center gap-1.5 border border-[#e6e3da]/12 bg-[#141517]/55 px-2 py-0.5 text-[9px] font-mono-tech tracking-[0.16em] text-[#b9b6ab]/70 uppercase"
    >
      <span class="h-1 w-1 bg-[#9ff7c4]"></span>
      <span>STEALTH</span>
    </div>
    <div
      class="pointer-events-none hidden sm:flex absolute bottom-16 right-6 items-center gap-1.5 border border-[#e6e3da]/12 bg-[#141517]/55 px-2 py-0.5 text-[9px] font-mono-tech tracking-[0.16em] text-[#b9b6ab]/70 uppercase"
    >
      <span class="h-1 w-1 bg-[#9ff7c4]"></span>
      <span>LOCAL · 0 TELEMETRY</span>
    </div>

    {#if showLoader}
      <!-- CrackIt Brand Splash Loader (Orbital Particle Ring Theme) -->
      <div class="relative z-10 flex-1 min-h-0 flex flex-col justify-between p-4 sm:p-6 overflow-y-auto hud-scroll">
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          onmousedown={handleDragRegionMouseDown}
          class="flex items-center justify-between select-none cursor-grab active:cursor-grabbing shrink-0 gap-2"
        >
          <div class="inline-flex items-center gap-2 text-[11px] font-mono-tech tracking-[0.18em] text-[#e6e3da] pointer-events-none">
            <GripHorizontal class="w-3.5 h-3.5 text-[#9a988e]" />
            <img src={crackitLogo} alt="CrackIt logo" class="w-5 h-5 object-contain" />
            <span class="font-medium">CrackIt</span>
          </div>
          <button
            type="button"
            onclick={skipIntroLoader}
            class="rounded-full border border-[#e6e3da]/15 bg-[#1b1d20]/80 hover:border-[#9ff7c4]/50 px-3 py-1 text-[10px] font-mono-tech uppercase tracking-[0.14em] text-[#c7c4b8] hover:text-[#9ff7c4] transition-colors cursor-pointer"
          >
            Skip →
          </button>
        </div>

        <div class="flex flex-col items-center justify-center text-center space-y-4 my-auto py-4">
          <div class="inline-flex items-center gap-2 border border-[#e6e3da]/18 bg-[#16181b]/85 px-3 py-1 text-[10px] font-mono-tech uppercase tracking-[0.18em] text-[#9ff7c4]">
            <span class="h-1.5 w-1.5 rounded-full bg-[#9ff7c4] led-pulse"></span>
            <span>Initializing Invisible Copilot</span>
          </div>

          <div class="space-y-1">
            <h1 class="font-editorial text-4xl sm:text-5xl tracking-[0.04em] uppercase leading-[0.95] text-[#9ff7c4]">
              Your Workspace<br />Is Protected
            </h1>
            <p class="text-xs text-[#c7c4b8] max-w-sm mx-auto pt-1 leading-relaxed">
              {loadProgress < 50
                ? 'Enabling screen-share invisibility & non-focus lock...'
                : loadProgress < 90
                  ? 'Preparing local OCR, voice engine & Code Sidebar...'
                  : 'Installer setup environment ready'}
            </p>
          </div>

          <div class="w-full max-w-64 space-y-2 pt-1">
            <div class="h-1 w-full rounded-full bg-[#e6e3da]/12 overflow-hidden">
              <div
                class="h-full rounded-full bg-[#9ff7c4] transition-all duration-150"
                style={`width: ${loadProgress}%`}
              ></div>
            </div>
            <div class="text-[10px] font-mono-tech uppercase tracking-[0.16em] text-[#9a988e]">
              Loading CrackIt · {loadProgress}%
            </div>
          </div>

          {#if githubStats}
            <div class="capsule-dashed inline-flex">
              <button
                type="button"
                onclick={() => onOpenUrl?.(githubStats.repoUrl)}
                class="inline-flex items-center gap-3 rounded-full bg-[#222428] hover:bg-[#2a2d32] px-4 py-1.5 text-[10px] font-mono-tech text-[#e6e3da] transition-colors cursor-pointer"
              >
                <span class="inline-flex items-center gap-1 text-[#9ff7c4]">
                  <Star class="w-3 h-3 fill-[#9ff7c4]" />
                  {githubStats.stars.toLocaleString()} stars
                </span>
                <span class="text-[#6d6b64]">·</span>
                <span class="inline-flex items-center gap-1 text-[#e6e3da]">
                  <Download class="w-3 h-3 text-[#9ff7c4]" />
                  {githubStats.downloads.toLocaleString()} downloads
                </span>
              </button>
            </div>
          {/if}
        </div>

        <div class="flex items-center justify-between gap-3 text-[10px] font-mono-tech text-[#9a988e] shrink-0 flex-wrap">
          <button
            type="button"
            onclick={() => onOpenUrl?.('https://github.com/anshcodes22')}
            class="inline-flex items-center gap-1.5 rounded-full border border-[#e6e3da]/15 bg-[#16181b]/80 px-3 py-1 hover:border-[#9ff7c4]/45 hover:text-[#9ff7c4] transition-colors cursor-pointer"
          >
            <span class="h-1.5 w-1.5 rounded-full bg-[#9ff7c4]"></span>
            <span>@AnshCodes</span>
          </button>
          <button
            type="button"
            onclick={() => onOpenUrl?.('https://github.com/anshcodes22/just-crack-it.io')}
            class="hover:text-[#9ff7c4] transition-colors cursor-pointer uppercase tracking-[0.14em]"
          >
            GitHub · CrackIt
          </button>
        </div>
      </div>
    {:else}
      <!-- Editorial Obsidian Installation Steps (Particle Wave Ribbon Theme) -->
      <div class="relative z-10 flex-1 flex flex-col p-4 sm:p-6 min-h-0">
        <!-- Top Brand Bar & Connected Circular Stepper -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          onmousedown={handleDragRegionMouseDown}
          class="flex items-center justify-between flex-wrap pb-3 border-b border-[#e6e3da]/12 select-none cursor-grab active:cursor-grabbing gap-3 shrink-0"
        >
          <div class="flex items-center gap-2.5 pointer-events-none shrink-0">
            <GripHorizontal class="w-3.5 h-3.5 text-[#87857c]" />
            <img src={crackitLogo} alt="CrackIt logo" class="w-6 h-6 object-contain" />
            <div>
              <div class="text-xs font-mono-tech font-medium tracking-[0.18em] text-[#ece9df] leading-tight">
                CrackIt
              </div>
              <div class="text-[9px] font-mono-tech tracking-[0.14em] text-[#9a988e] uppercase leading-tight">
                Setup Installer · v1.0.0
              </div>
            </div>
          </div>

          <div class="flex items-start gap-0">
            {#each stepsMeta as item, idx (item.id)}
              <div class="flex items-center">
                <button
                  type="button"
                  onclick={() => {
                    if (item.id <= step) step = item.id;
                  }}
                  class="flex flex-col items-center gap-1 cursor-pointer group"
                >
                  <span
                    class="h-6 w-6 rounded-full border flex items-center justify-center text-[10px] font-mono-tech transition-all {step === item.id
                      ? 'bg-[#9ff7c4] border-[#9ff7c4] text-[#141517] font-semibold'
                      : step > item.id
                        ? 'bg-[#202422] border-[#9ff7c4]/60 text-[#9ff7c4]'
                        : 'bg-[#181a1d]/85 border-[#e6e3da]/25 text-[#9a988e] group-hover:border-[#e6e3da]/50'}"
                  >
                    {#if step > item.id}
                      <Check class="w-3 h-3" />
                    {:else}
                      {item.code}
                    {/if}
                  </span>
                  <span
                    class="text-[8px] font-mono-tech tracking-[0.16em] uppercase {step === item.id
                      ? 'text-[#9ff7c4]'
                      : 'text-[#87857c]'}"
                  >
                    {item.label}
                  </span>
                </button>
                {#if idx < stepsMeta.length - 1}
                  <div
                    class="h-px w-5 sm:w-7 -mt-3.5 mx-1 transition-colors {step > item.id
                      ? 'bg-[#9ff7c4]/55'
                      : 'bg-[#e6e3da]/20'}"
                  ></div>
                {/if}
              </div>
            {/each}
          </div>
        </div>

        <!-- Scrollable Step Body -->
        <div class="flex-1 min-h-0 overflow-y-auto hud-scroll py-4 space-y-4">
          {#if step === 1}
            <div class="space-y-4">
              <div class="rounded-2xl border border-[#e6e3da]/14 bg-[#181a1d]/82 backdrop-blur-sm p-4 sm:p-5 space-y-3">
                <div class="flex items-center justify-between gap-2 flex-wrap">
                  <div class="inline-flex items-center gap-1.5 border border-[#9ff7c4]/30 bg-[#9ff7c4]/10 px-2.5 py-0.5 text-[10px] font-mono-tech uppercase tracking-[0.12em] text-[#9ff7c4]">
                    <Shield class="w-3 h-3" />
                    <span>Invisible on Screen Share</span>
                  </div>

                  <button
                    type="button"
                    onclick={() => onOpenUrl?.(githubStats?.repoUrl ?? 'https://github.com/anshcodes22/just-crack-it.io')}
                    class="inline-flex items-center gap-2 rounded-full border border-[#e6e3da]/15 bg-[#121315]/90 hover:border-[#9ff7c4]/45 px-2.5 py-0.5 text-[10px] font-mono-tech text-[#e6e3da] transition-colors cursor-pointer"
                    title="Open CrackIt by AnshCodes on GitHub"
                  >
                    <span class="inline-flex items-center gap-1 text-[#9ff7c4]">
                      <Star class="w-3 h-3 fill-[#9ff7c4]" />
                      {githubStats ? githubStats.stars.toLocaleString() : 'GitHub'}
                    </span>
                    {#if githubStats}
                      <span class="text-[#6d6b64]">·</span>
                      <span class="inline-flex items-center gap-1 text-[#e6e3da]">
                        <Download class="w-3 h-3 text-[#9ff7c4]" />
                        {githubStats.downloads.toLocaleString()}
                      </span>
                    {/if}
                    <ExternalLink class="w-2.5 h-2.5 text-[#9a988e]" />
                  </button>
                </div>

                <h1 class="font-editorial uppercase text-2xl sm:text-3xl tracking-[0.03em] leading-[1.02] text-[#9ff7c4]">
                  Undetectable AI Copilot Built for Live Screens
                </h1>
                <p class="text-xs text-[#cfccc0] leading-relaxed">
                  Zero accounts, zero telemetry. CrackIt hides from Zoom, Teams, Meet, Discord & OBS, hears audio invisibly offline, and types clean code without touching your clipboard.
                </p>
              </div>

              <div class="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
                <div class="rounded-xl border border-[#e6e3da]/12 bg-[#181a1d]/85 p-3 space-y-1.5">
                  <div class="flex items-center justify-between">
                    <AudioLines class="w-4 h-4 text-[#9ff7c4]" />
                    <span class="text-[8px] font-mono-tech uppercase tracking-[0.15em] text-[#87857c]">[ ▪ WHISPER ]</span>
                  </div>
                  <div class="text-[11px] font-semibold text-[#ece9df]">Invisible Audio Input</div>
                  <div class="text-[10px] text-[#a9a69b] leading-snug">
                    Silent mic + speaker loopback capture offline via Whisper — zero cloud keys.
                  </div>
                </div>
                <div class="rounded-xl border border-[#e6e3da]/12 bg-[#181a1d]/85 p-3 space-y-1.5">
                  <div class="flex items-center justify-between">
                    <EyeOff class="w-4 h-4 text-[#9ff7c4]" />
                    <span class="text-[8px] font-mono-tech uppercase tracking-[0.15em] text-[#87857c]">[ ▪ STEALTH ]</span>
                  </div>
                  <div class="text-[11px] font-semibold text-[#ece9df]">Stealth Screen & Focus</div>
                  <div class="text-[10px] text-[#a9a69b] leading-snug">
                    Hidden on recordings; clicking controls never triggers browser tab-switch alerts.
                  </div>
                </div>
                <div class="rounded-xl border border-[#e6e3da]/12 bg-[#181a1d]/85 p-3 space-y-1.5">
                  <div class="flex items-center justify-between">
                    <Keyboard class="w-4 h-4 text-[#9ff7c4]" />
                    <span class="text-[8px] font-mono-tech uppercase tracking-[0.15em] text-[#87857c]">[ ▪ TYPER ]</span>
                  </div>
                  <div class="text-[11px] font-semibold text-[#ece9df]">Snip & Code Auto-Type</div>
                  <div class="text-[10px] text-[#a9a69b] leading-snug">
                    Instant screen/area OCR, clean Code Sidebar & Play/Pause humanized typing.
                  </div>
                </div>
              </div>

              <div class="rounded-xl border border-[#9ff7c4]/25 bg-[#121316]/85 px-3.5 py-2.5 text-xs flex items-center justify-between gap-2 flex-wrap">
                <span class="text-[#dfdcd1]">{stealth.summary}</span>
                <span class="inline-flex items-center gap-1 text-[10px] font-mono-tech uppercase tracking-[0.12em] text-[#9ff7c4] shrink-0">
                  <CheckCircle2 class="w-3.5 h-3.5" /> Ready
                </span>
              </div>
            </div>
          {:else if step === 2}
            <div class="space-y-4">
              <div class="flex items-start justify-between gap-3">
                <div>
                  <h1 class="font-editorial uppercase text-2xl sm:text-3xl tracking-[0.03em] leading-[1.02] text-[#9ff7c4]">
                    Connect Your AI Engine
                  </h1>
                  <p class="text-xs text-[#b8b5aa] mt-1">
                    Pick a default provider & paste your key, or switch anytime among 7 providers in Settings (<kbd class="font-mono-tech text-[#ece9df]">Ctrl+,</kbd>).
                  </p>
                </div>
                <div class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-[#9ff7c4]/12 border border-[#9ff7c4]/30">
                  <Cpu class="w-4 h-4 text-[#9ff7c4]" />
                </div>
              </div>

              <div class="grid grid-cols-1 sm:grid-cols-2 gap-2">
                {#each [
                  { id: 'gemini', title: 'Google Gemini', sub: 'Fastest multimodal · Free tier' },
                  { id: 'groq', title: 'Groq', sub: 'Ultra-low latency Llama / Whisper' },
                  { id: 'openrouter', title: 'OpenRouter', sub: 'All models via single key' },
                  { id: 'ollama', title: 'Local Ollama', sub: '100% offline · No API key' },
                ] as item (item.id)}
                  <button
                    type="button"
                    onclick={() => {
                      draft.routes = draft.routes.map((r) => ({
                        ...r,
                        enabled: r.provider === item.id,
                      }));
                      apiKeyDraft = '';
                      keySavedNotice = null;
                      verifyState = null;
                    }}
                    class="rounded-xl border p-3 text-left text-xs transition-all cursor-pointer {draft.routes.find((r) => r.provider === item.id)?.enabled
                      ? 'border-[#9ff7c4]/65 bg-[#9ff7c4]/12 text-[#ece9df]'
                      : 'border-[#e6e3da]/12 bg-[#181a1d]/85 text-[#c7c4b8] hover:border-[#e6e3da]/30'}"
                  >
                    <div class="flex items-center justify-between gap-2">
                      <span class="font-semibold">{item.title}</span>
                      {#if apiKeysConfigured[item.id]}
                        <span class="inline-flex items-center gap-0.5 rounded-full bg-[#9ff7c4]/18 px-1.5 py-0.5 text-[9px] font-mono-tech text-[#9ff7c4]">
                          <Check class="w-2.5 h-2.5" /> Saved
                        </span>
                      {/if}
                    </div>
                    <div class="text-[10px] text-[#9a988e] mt-1">{item.sub}</div>
                  </button>
                {/each}
              </div>

              {#if activeProvider === 'ollama'}
                <div class="rounded-xl border border-[#e6e3da]/12 bg-[#121316]/85 px-3.5 py-3 text-[11px] text-[#cfccc0]">
                  No API key needed — connects directly to local Ollama at <span class="font-mono-tech text-[#9ff7c4]">http://127.0.0.1:11434</span>.
                </div>
              {:else}
                <div class="rounded-xl border border-[#e6e3da]/12 bg-[#121316]/88 p-3.5 space-y-2">
                  <div class="flex items-center justify-between text-[11px]">
                    <span class="inline-flex items-center gap-1.5 font-medium text-[#ece9df] capitalize">
                      <KeyRound class="w-3.5 h-3.5 text-[#9ff7c4]" />
                      {activeProvider} API Key
                    </span>
                    {#if apiKeysConfigured[activeProvider]}
                      <span class="text-[10px] font-mono-tech text-[#9ff7c4]">Key Stored Securely</span>
                    {/if}
                  </div>
                  <div class="flex items-center gap-1.5 flex-wrap sm:flex-nowrap">
                    <input
                      type="password"
                      bind:value={apiKeyDraft}
                      onkeydown={(e) => {
                        if (e.key === 'Enter') saveInlineKey();
                      }}
                      placeholder={apiKeysConfigured[activeProvider] ? '•••••••••••• (enter new to replace)' : `Paste ${activeProvider} API key...`}
                      class="flex-1 min-w-[160px] rounded-lg border border-[#e6e3da]/15 bg-[#0e0f11] px-2.5 py-1.5 text-[11px] font-mono-tech text-[#ece9df] outline-none focus:border-[#9ff7c4]/60 select-text"
                    />
                    <button
                      type="button"
                      disabled={!apiKeyDraft.trim()}
                      onclick={saveInlineKey}
                      class="rounded-lg bg-[#9ff7c4] hover:bg-[#b6fad3] disabled:opacity-40 px-3 py-1.5 text-[11px] font-mono-tech font-medium text-[#141517] cursor-pointer"
                    >
                      Save Key
                    </button>
                    {#if onVerifyKey}
                      <button
                        type="button"
                        disabled={verifying || (!apiKeyDraft.trim() && !apiKeysConfigured[activeProvider])}
                        onclick={() => void testInlineKey()}
                        class="rounded-lg border border-[#e6e3da]/18 bg-[#212327] hover:bg-[#2a2d32] disabled:opacity-40 px-2.5 py-1.5 text-[11px] font-mono-tech text-[#ece9df] cursor-pointer"
                      >
                        {verifying ? '...' : 'Test'}
                      </button>
                    {/if}
                  </div>
                  <p class="text-[10px] text-[#9a988e]">
                    {#if activeProvider === 'gemini'}
                      Stored locally in {credentialStoreName} · Starts with <span class="font-mono-tech text-[#dfdcd1]">AIza...</span>
                    {:else if activeProvider === 'groq'}
                      Stored locally in {credentialStoreName} · Starts with <span class="font-mono-tech text-[#dfdcd1]">gsk_...</span>
                    {:else if activeProvider === 'openrouter'}
                      Stored locally in {credentialStoreName} · Starts with <span class="font-mono-tech text-[#dfdcd1]">sk-or-...</span>
                    {:else}
                      Stored locally in {credentialStoreName} · Optional URL & extra options in Settings
                    {/if}
                  </p>
                  {#if keySavedNotice}
                    <div class="text-[10px] text-[#9ff7c4]">{keySavedNotice}</div>
                  {/if}
                  {#if verifyState}
                    <div class="text-[10px] {verifyState.ok ? 'text-[#9ff7c4]' : 'text-rose-300'}">
                      {verifyState.msg}
                    </div>
                  {/if}
                </div>
              {/if}
            </div>
          {:else}
            <div class="space-y-4">
              <div class="flex items-start justify-between gap-3">
                <div>
                  <h1 class="font-editorial uppercase text-2xl sm:text-3xl tracking-[0.03em] leading-[1.02] text-[#9ff7c4]">
                    Offline Voice & Quick Shortcuts
                  </h1>
                  <p class="text-xs text-[#b8b5aa] mt-1">
                    Pick your private offline speech model (no cloud key needed). Download or switch models anytime in Settings.
                  </p>
                </div>
                <div class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-[#9ff7c4]/12 border border-[#9ff7c4]/30">
                  <Mic class="w-4 h-4 text-[#9ff7c4]" />
                </div>
              </div>

              <div class="space-y-2">
                {#each [
                  { id: 'base.en.q5_1', title: 'Base English · Instant (~60 MB)', desc: 'Fastest startup and low memory usage on laptops.' },
                  { id: 'small.q5_0', title: 'Small Multilingual · Recommended (~190 MB)', desc: 'Great accuracy for technical terms & interviews.' },
                ] as model (model.id)}
                  <button
                    type="button"
                    onclick={() => {
                      draft.whisperModel = model.id as AppSettings['whisperModel'];
                    }}
                    class="w-full rounded-xl border p-3 text-left text-xs transition-all cursor-pointer flex items-center justify-between gap-3 {draft.whisperModel === model.id
                      ? 'border-[#9ff7c4]/65 bg-[#9ff7c4]/12 text-[#ece9df]'
                      : 'border-[#e6e3da]/12 bg-[#181a1d]/85 text-[#c7c4b8] hover:border-[#e6e3da]/30'}"
                  >
                    <div>
                      <div class="font-semibold">{model.title}</div>
                      <div class="text-[10px] text-[#9a988e] mt-0.5">{model.desc}</div>
                    </div>
                    {#if draft.whisperModel === model.id}
                      <CheckCircle2 class="w-4 h-4 text-[#9ff7c4] shrink-0" />
                    {/if}
                  </button>
                {/each}
              </div>

              <div class="rounded-xl border border-[#e6e3da]/12 bg-[#121316]/88 p-3 grid grid-cols-1 sm:grid-cols-2 gap-x-4 gap-y-1.5 text-[10px]">
                <div class="flex items-center justify-between">
                  <span class="text-[#9a988e]">Whole Screen</span>
                  <kbd class="font-mono-tech px-1.5 py-0.5 rounded border border-[#e6e3da]/12 bg-[#1c1e22] text-[#9ff7c4]">{formatAccelerator(resolveShortcut(draft.shortcuts, 'snap'))}</kbd>
                </div>
                <div class="flex items-center justify-between">
                  <span class="text-[#9a988e]">Select Area</span>
                  <kbd class="font-mono-tech px-1.5 py-0.5 rounded border border-[#e6e3da]/12 bg-[#1c1e22] text-[#9ff7c4]">{formatAccelerator(resolveShortcut(draft.shortcuts, 'snip'))}</kbd>
                </div>
                <div class="flex items-center justify-between">
                  <span class="text-[#9a988e]">Listen Audio</span>
                  <kbd class="font-mono-tech px-1.5 py-0.5 rounded border border-[#e6e3da]/12 bg-[#1c1e22] text-[#9ff7c4]">{formatAccelerator(resolveShortcut(draft.shortcuts, 'mic_toggle'))}</kbd>
                </div>
                <div class="flex items-center justify-between">
                  <span class="text-[#9a988e]">Settings</span>
                  <kbd class="font-mono-tech px-1.5 py-0.5 rounded border border-[#e6e3da]/12 bg-[#1c1e22] text-[#ece9df]">{formatAccelerator(resolveShortcut(draft.shortcuts, 'settings'))}</kbd>
                </div>
              </div>
            </div>
          {/if}
        </div>

        <!-- Bottom Bar with Dashed Capsule CTA -->
        <div class="flex items-center justify-between pt-3.5 border-t border-[#e6e3da]/12 shrink-0 gap-2 flex-wrap">
          <div class="flex items-center gap-2.5 flex-wrap">
            <button
              type="button"
              disabled={step === 1}
              onclick={() => (step = Math.max(1, step - 1))}
              class="rounded-full px-3 py-1 text-[10px] font-mono-tech uppercase tracking-[0.12em] text-[#a9a69b] hover:text-[#ece9df] disabled:opacity-0 cursor-pointer"
            >
              Back
            </button>
            <button
              type="button"
              onclick={() => onOpenUrl?.('https://github.com/anshcodes22')}
              class="inline-flex items-center gap-1.5 rounded-full border border-[#e6e3da]/15 bg-[#121316]/85 px-2.5 py-1 text-[10px] font-mono-tech text-[#9a988e] hover:text-[#9ff7c4] hover:border-[#9ff7c4]/40 transition-colors cursor-pointer"
            >
              <span class="h-1.5 w-1.5 rounded-full bg-[#9ff7c4]"></span>
              <span>@AnshCodes</span>
            </button>
            <button
              type="button"
              onclick={() => onOpenUrl?.('https://github.com/anshcodes22/just-crack-it.io')}
              class="text-[10px] font-mono-tech text-[#9a988e] hover:text-[#9ff7c4] transition-colors cursor-pointer"
            >
              GitHub · CrackIt
            </button>
          </div>

          <div class="capsule-dashed inline-flex items-center">
            {#if step < 3}
              <button
                type="button"
                onclick={() => (step += 1)}
                class="inline-flex items-center gap-1.5 rounded-full bg-[#9ff7c4] hover:bg-[#b8fbd4] px-4 py-1.5 text-[11px] font-mono-tech font-medium uppercase tracking-[0.1em] text-[#141517] transition-colors cursor-pointer"
              >
                Continue <ArrowRight class="w-3.5 h-3.5" />
              </button>
            {:else}
              <button
                type="button"
                onclick={finish}
                class="inline-flex items-center gap-1.5 rounded-full bg-[#9ff7c4] hover:bg-[#b8fbd4] px-4 py-1.5 text-[11px] font-mono-tech font-medium uppercase tracking-[0.1em] text-[#141517] transition-all cursor-pointer"
              >
                Launch CrackIt <ArrowRight class="w-3.5 h-3.5" />
              </button>
            {/if}
          </div>
        </div>
      </div>
    {/if}
  </div>
</div>
