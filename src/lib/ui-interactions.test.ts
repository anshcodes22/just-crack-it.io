// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import { defaultSettings } from '../stores/app.svelte';
import AnswerDeck from '../windows/AnswerDeck.svelte';
import CommandPill from '../windows/CommandPill.svelte';
import Onboarding from '../windows/Onboarding.svelte';
import SettingsDrawer from '../windows/SettingsDrawer.svelte';
import UpdatePrompt from '../windows/UpdatePrompt.svelte';
import NotepadWindow from '../windows/NotepadWindow.svelte';

describe('CommandPill toolbar layout', () => {
  it('renders without fixed mode or language dropdowns and dispatches toolbar actions', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onSnap = vi.fn();
    const onToggleAnswer = vi.fn();
    const instance = mount(CommandPill, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        listening: false,
        answerOpen: false,
        onSnap,
        onSnip: vi.fn(),
        onToggleMic: vi.fn(),
        onCycleAudioMode: vi.fn(),
        onToggleAnswer,
        onToggleClickThrough: vi.fn(),
        onOpenSettings: vi.fn(),
        onHideAll: vi.fn(),
      },
    });
    flushSync();

    const buttons = Array.from(target.querySelectorAll('button'));
    expect(buttons.some((b) => b.textContent?.includes('DSA'))).toBe(false);
    expect(buttons.some((b) => b.textContent?.includes('C++'))).toBe(false);

    const snapBtn = buttons.find((b) => b.textContent?.includes('Snap')) as HTMLButtonElement;
    snapBtn.click();
    expect(onSnap).toHaveBeenCalledTimes(1);

    const chatBtn = buttons.find((b) => b.title.includes('Open / close Chat box')) as HTMLButtonElement;
    chatBtn.click();
    expect(onToggleAnswer).toHaveBeenCalledTimes(1);

    unmount(instance);
    target.remove();
  });
});

describe('SettingsDrawer tabs & API key UI', () => {
  it('switches across all settings tabs and saves API keys', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onSave = vi.fn();
    const onSaveKey = vi.fn();
    const instance = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        onSave,
        onSaveKey,
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    const findTab = (label: string) =>
      Array.from(target.querySelectorAll('button')).find((b) =>
        b.textContent?.includes(label)
      ) as HTMLButtonElement;

    findTab('Audio & Whisper').click();
    flushSync();
    expect(target.textContent).toContain('Voice Recognition Engine');

    findTab('Prompt & Profile').click();
    flushSync();
    expect(target.textContent).toContain('Your Resume & Role Context');
    expect(target.textContent).toContain('Per-Chat Prompts (General by Default)');
    expect(target.textContent).not.toContain('Default Answer Style');
    expect(target.textContent).not.toContain('Preferred Coding Language');

    findTab('Stealth & Keys').click();
    flushSync();
    expect(target.textContent).toContain('Global Shortcuts');

    const snapShortcutBtn = target.querySelector('button[data-shortcut-action="snap"]') as HTMLButtonElement;
    expect(snapShortcutBtn.textContent?.trim()).toBe('Ctrl+Shift+S');
    snapShortcutBtn.click();
    flushSync();
    expect(snapShortcutBtn.textContent?.trim()).toBe('Press keys...');

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, altKey: true, bubbles: true }));
    flushSync();
    expect(snapShortcutBtn.textContent?.trim()).toBe('Ctrl+Alt+K');
    expect(onSave).toHaveBeenCalledWith(
      expect.objectContaining({
        shortcuts: expect.objectContaining({ snap: 'CommandOrControl+Alt+K' }),
      })
    );

    findTab('AI Models').click();
    flushSync();
    expect(target.textContent).toContain('Google Gemini');
    expect(target.textContent).toContain('OpenAI');
    expect(target.textContent).toContain('Anthropic Claude');

    const geminiInput = target.querySelector('input[type="password"]') as HTMLInputElement;
    geminiInput.value = 'test-gemini-key';
    geminiInput.dispatchEvent(new Event('input', { bubbles: true }));
    const saveBtn = Array.from(target.querySelectorAll('button')).find(
      (b) => b.textContent?.trim() === 'Save'
    ) as HTMLButtonElement;
    saveBtn.click();
    flushSync();
    expect(onSaveKey).toHaveBeenCalledWith('gemini', 'test-gemini-key');

    unmount(instance);
    target.remove();
  });
});

describe('Onboarding Step 2 API key setup', () => {
  it('allows selecting provider and saving API key directly in onboarding', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onSaveKey = vi.fn();
    const onOpenUrl = vi.fn();
    const instance = mount(Onboarding, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        githubStats: {
          stars: 1229,
          downloads: 10626,
          forks: 289,
          repoUrl: 'https://github.com/anshcodes22/just-crack-it.io',
        },
        onSaveKey,
        onOpenUrl,
        onFinish: vi.fn(),
      },
    });
    flushSync();

    expect(target.textContent).toContain('CrackIt');
    expect(target.querySelector('.opaque-mode')).not.toBeNull();
    expect(target.textContent).toContain('Initializing Invisible Copilot');
    expect(target.textContent).toContain('1,229 stars');
    expect(target.textContent).toContain('10,626 downloads');
    const skipBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Skip')
    ) as HTMLButtonElement;
    skipBtn.click();
    flushSync();
    expect(target.textContent).toContain('Invisible on Screen Share');
    expect(target.textContent).toContain('Invisible Audio Input');
    expect(target.textContent).toContain('Stealth Screen & Focus');
    expect(target.textContent).toContain('Snip & Code Auto-Type');

    const repoBadge = target.querySelector('button[title="Open CrackIt by AnshCodes on GitHub"]') as HTMLButtonElement;
    expect(repoBadge.textContent).toContain('1,229');
    expect(repoBadge.textContent).toContain('10,626');
    repoBadge.click();
    expect(onOpenUrl).toHaveBeenCalledWith('https://github.com/anshcodes22/just-crack-it.io');

    const continueBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Continue')
    ) as HTMLButtonElement;
    continueBtn.click();
    flushSync();

    expect(target.textContent).toContain('gemini API Key');
    const keyInput = target.querySelector('input[type="password"]') as HTMLInputElement;
    keyInput.value = 'AIza-demo-test-key';
    keyInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    const saveKeyBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Save Key')
    ) as HTMLButtonElement;
    saveKeyBtn.click();
    flushSync();

    expect(onSaveKey).toHaveBeenCalledWith('gemini', 'AIza-demo-test-key');

    unmount(instance);
    target.remove();
  });
});

describe('AnswerDeck auto-type Play/Pause/End & Pill settings click', () => {
  it('renders Pause/Play/End buttons during auto-type and dispatches callbacks', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onPauseAutoType = vi.fn();
    const onStopAutoType = vi.fn();
    const instance = mount(AnswerDeck, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        entries: [
          {
            id: '1',
            prompt: 'solve',
            source: 'screen',
            skillId: 'dsa',
            content: '```cpp\nint x = 1;\n```',
            streaming: false,
            createdAt: Date.now(),
          },
        ],
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'typing', typedChars: 4, totalChars: 10 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onPauseAutoType,
        onResumeAutoType: vi.fn(),
        onStopAutoType,
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    expect(target.textContent).toContain('4/10');
    const pauseBtn = target.querySelector('button[title="Pause auto-typing"]') as HTMLButtonElement;
    const stopBtn = target.querySelector('button[title="End auto-typing (Esc)"]') as HTMLButtonElement;
    expect(pauseBtn).not.toBeNull();
    expect(stopBtn).not.toBeNull();
    pauseBtn.click();
    stopBtn.click();
    expect(onPauseAutoType).toHaveBeenCalledTimes(1);
    expect(onStopAutoType).toHaveBeenCalledTimes(1);

    unmount(instance);
    target.remove();

    // Verify Play (Resume) button when paused
    const pausedTarget = document.createElement('div');
    document.body.appendChild(pausedTarget);
    const onResumeAutoType = vi.fn();
    const pausedInstance = mount(AnswerDeck, {
      target: pausedTarget,
      props: {
        settings: structuredClone(defaultSettings),
        entries: [],
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'paused', typedChars: 4, totalChars: 10 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onPauseAutoType: vi.fn(),
        onResumeAutoType,
        onStopAutoType: vi.fn(),
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    expect(pausedTarget.textContent).toContain('Paused');
    const playBtn = pausedTarget.querySelector('button[title="Resume auto-typing (Play)"]') as HTMLButtonElement;
    expect(playBtn).not.toBeNull();
    playBtn.click();
    expect(onResumeAutoType).toHaveBeenCalledTimes(1);

    unmount(pausedInstance);
    pausedTarget.remove();
  });

  it('triggers Settings and Snip buttons cleanly and collapses open menus', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onOpenSettings = vi.fn();
    const onSnip = vi.fn();
    const instance = mount(CommandPill, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        listening: false,
        answerOpen: false,
        onSnap: vi.fn(),
        onSnip,
        onToggleMic: vi.fn(),
        onCycleAudioMode: vi.fn(),
        onToggleAnswer: vi.fn(),
        onToggleClickThrough: vi.fn(),
        onOpenSettings,
        onHideAll: vi.fn(),
      },
    });
    flushSync();

    const settingsBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.title.includes('Settings & API Keys')
    ) as HTMLButtonElement;
    settingsBtn.click();
    flushSync();
    expect(onOpenSettings).toHaveBeenCalledTimes(1);

    const snipBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.title.includes('Select region snip')
    ) as HTMLButtonElement;
    snipBtn.click();
    flushSync();
    expect(onSnip).toHaveBeenCalledTimes(1);

    unmount(instance);
    target.remove();
  });
});

describe('Single-session AnswerDeck, Voice Input, Guide & Logs, and Whisper controls', () => {
  it('renders single-session multi-source turns, loading state, voice button, New Session, and @TechyCSR link', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onToggleMic = vi.fn();
    const onClearHistory = vi.fn();
    const onOpenUrl = vi.fn();
    const onCopyText = vi.fn();
    const onAutoTypeText = vi.fn();
    const onSelectSession = vi.fn();
    const onCreateSession = vi.fn();
    const onDeleteSession = vi.fn();
    const sessionEntries = [
      {
        id: 't1',
        prompt: 'Screen problem',
        source: 'screen' as const,
        skillId: 'dsa',
        content: 'Use two pointers.\n\n```python\ndef two_sum(nums, target):\n    return [0, 1]\n```',
        streaming: false,
        createdAt: Date.now() - 1000,
      },
      {
        id: 't2',
        prompt: 'Capturing selected region and analyzing...',
        source: 'snip' as const,
        skillId: 'dsa',
        content: '',
        streaming: true,
        createdAt: Date.now(),
      },
    ];
    const instance = mount(AnswerDeck, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        sessions: [
          { id: 'c1', title: 'Chat 1', createdAt: 1, updatedAt: 1, entries: [] },
          { id: 'c2', title: 'Chat 2', createdAt: 2, updatedAt: 2, entries: sessionEntries },
        ],
        activeSessionId: 'c2',
        entries: sessionEntries,
        activeIndex: 1,
        liveTranscript: null,
        listening: false,
        onSelectSession,
        onCreateSession,
        onDeleteSession,
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onToggleMic,
        onOpenUrl,
        onCopyText,
        onAutoTypeText,
        onClearHistory,
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    expect(target.textContent).toContain('Use two pointers.');
    expect(target.textContent).toContain('Snip');
    expect(target.textContent).toContain('Analyzing context & generating answer...');
    expect(target.textContent).toContain('Code Sidebar');
    expect(target.textContent).toContain('def two_sum');
    expect(target.querySelector('.prose-hud')?.textContent).not.toContain('def two_sum');
    expect(target.textContent).toContain('2/2 · Chat 2');
    expect(target.textContent).toContain('@AnshCodes');
    expect(target.textContent).toContain('CrackIt');

    const prevChatBtn = target.querySelector('button[title^="Previous saved chat"]') as HTMLButtonElement;
    prevChatBtn.click();
    expect(onSelectSession).toHaveBeenCalledWith('c1');

    const micBtn = target.querySelector('button[title*="Voice input"]') as HTMLButtonElement;
    micBtn.click();
    expect(onToggleMic).toHaveBeenCalledTimes(1);

    const sidebarCopyBtn = Array.from(target.querySelectorAll('aside button')).find((b) =>
      b.textContent?.trim() === 'Copy'
    ) as HTMLButtonElement;
    sidebarCopyBtn.click();
    expect(onCopyText).toHaveBeenCalledWith('def two_sum(nums, target):\n    return [0, 1]');

    const sidebarTypeBtn = Array.from(target.querySelectorAll('aside button')).find((b) =>
      b.textContent?.trim() === 'Type'
    ) as HTMLButtonElement;
    sidebarTypeBtn.click();
    expect(onAutoTypeText).toHaveBeenCalledWith('def two_sum(nums, target):\n    return [0, 1]');

    const toggleCodeBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Code (1)')
    ) as HTMLButtonElement;
    toggleCodeBtn.click();
    flushSync();
    expect(target.querySelector('aside')).toBeNull();
    expect(target.querySelector('.prose-hud')?.textContent).toContain('def two_sum');
    toggleCodeBtn.click();
    flushSync();
    expect(target.querySelector('aside')).not.toBeNull();
    expect(target.querySelector('.prose-hud')?.textContent).not.toContain('def two_sum');

    const newChatBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('New Chat')
    ) as HTMLButtonElement;
    newChatBtn.click();
    expect(onCreateSession).toHaveBeenCalledTimes(1);

    const deleteChatBtn = target.querySelector('button[title="Delete active chat"]') as HTMLButtonElement;
    deleteChatBtn.click();
    expect(onDeleteSession).toHaveBeenCalledWith('c2');

    const footerAuthorSpan = Array.from(target.querySelectorAll('span')).find(
      (s) => s.textContent?.trim() === '@AnshCodes'
    );
    expect(footerAuthorSpan).toBeTruthy();
    expect(footerAuthorSpan?.closest('button, a')).toBeNull();

    const footerBrandSpan = Array.from(target.querySelectorAll('span')).find(
      (s) => s.textContent?.trim() === 'CrackIt'
    );
    expect(footerBrandSpan).toBeTruthy();
    expect(footerBrandSpan?.closest('button, a')).toBeNull();
    expect(onOpenUrl).not.toHaveBeenCalled();

    unmount(instance);
    target.remove();
  });

  it('opens Guide & Logs tab and exposes Pause/Cancel on Whisper download', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onPauseDownload = vi.fn();
    const onCancelDownload = vi.fn();
    const onRefreshLogs = vi.fn();
    const onOpenUrl = vi.fn();
    const onResetDefaults = vi.fn();
    const onRestartOnboarding = vi.fn();
    const instance = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: {
          modelId: 'small.q5_0',
          downloadedBytes: 5_242_880,
          totalBytes: 10_485_760,
          percent: 50,
          done: false,
          status: 'downloading',
          error: null,
        },
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        githubStats: {
          stars: 1229,
          downloads: 10626,
          forks: 289,
          repoUrl: 'https://github.com/anshcodes22/just-crack-it.io',
        },
        logs: [
          { id: 1, timestampMs: 1700000000000, level: 'ERROR', source: 'ai::router', message: 'test err' },
        ],
        onSave: vi.fn(),
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onPauseDownload,
        onResumeDownload: vi.fn(),
        onCancelDownload,
        onRefreshLogs,
        onClearLogs: vi.fn(),
        onCopyText: vi.fn(),
        onOpenUrl,
        onSaveProfile: vi.fn(),
        onResetDefaults,
        onRestartOnboarding,
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    expect(target.querySelector('button[title="Start from the Onboarding setup screen"]')).toBeNull();
    const starsBtn = target.querySelector('button[title="Star CrackIt on GitHub"]') as HTMLButtonElement;
    expect(starsBtn.textContent).toContain('1,229');
    starsBtn.click();
    expect(onOpenUrl).toHaveBeenCalledWith('https://github.com/anshcodes22/just-crack-it.io');

    const resetBtn = target.querySelector('button[title="Reset all settings to default values"]') as HTMLButtonElement;
    resetBtn.click();
    flushSync();
    expect(onResetDefaults).toHaveBeenCalledTimes(1);
    expect(target.textContent).toContain('All settings restored to factory defaults');

    const voiceTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Audio & Whisper')
    ) as HTMLButtonElement;
    voiceTab.click();
    flushSync();

    const infoBtn = target.querySelector('button[title="What does this do?"]') as HTMLButtonElement;
    expect(infoBtn).not.toBeNull();
    infoBtn.click();
    flushSync();
    expect(target.textContent).toContain('convert speech to text privately on your PC with zero API cost');

    const pauseBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Pause')
    ) as HTMLButtonElement;
    const cancelBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Cancel')
    ) as HTMLButtonElement;
    pauseBtn.click();
    cancelBtn.click();
    expect(onPauseDownload).toHaveBeenCalledTimes(1);
    expect(onCancelDownload).toHaveBeenCalledTimes(1);

    const logsTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Guide & Logs')
    ) as HTMLButtonElement;
    logsTab.click();
    flushSync();
    expect(onRefreshLogs).toHaveBeenCalledTimes(1);
    expect(target.textContent).toContain('Quick Start (0 to 10 Workflow)');
    expect(target.textContent).toContain('test err');
    expect(target.textContent).toContain('@AnshCodes');
    expect(target.textContent).toContain('CrackIt');

    const onboardingBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Start from Onboarding')
    ) as HTMLButtonElement;
    onboardingBtn.click();
    expect(onRestartOnboarding).toHaveBeenCalledTimes(1);

    const aboutTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.trim() === 'About'
    ) as HTMLButtonElement;
    aboutTab.click();
    flushSync();
    expect(target.textContent).toContain('CrackIt');
    expect(target.textContent).toContain('Author & Maintainer');
    expect(target.textContent).toContain('GitHub · @AnshCodes');
    const websiteBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('GitHub · @AnshCodes')
    ) as HTMLButtonElement;
    websiteBtn.click();
    expect(onOpenUrl).toHaveBeenCalledWith('https://github.com/anshcodes22');

    const xBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('CrackIt Repo')
    ) as HTMLButtonElement;
    xBtn.click();
    expect(onOpenUrl).toHaveBeenCalledWith('https://github.com/anshcodes22/just-crack-it.io');

    unmount(instance);
    target.remove();
  });

  it('prevents Escape from closing Settings while a DropdownMenu is open', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onClose = vi.fn();
    const settingsInstance = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        onSave: vi.fn(),
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onClose,
        onQuit: vi.fn(),
      },
    });
    flushSync();

    const voiceTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Audio & Whisper')
    ) as HTMLButtonElement;
    voiceTab.click();
    flushSync();

    const engineBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Offline Voice')
    ) as HTMLButtonElement;
    engineBtn.click();
    flushSync();
    expect(target.querySelector('[role="listbox"]')).not.toBeNull();

    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    flushSync();
    expect(target.querySelector('[role="listbox"]')).toBeNull();
    expect(onClose).not.toHaveBeenCalled();

    unmount(settingsInstance);
    target.remove();
  });

  it('marks blocked mic/snap/snip controls aria-disabled and renders Set in Settings alert banner', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onToggleMic = vi.fn();
    const onOpenSettings = vi.fn();
    const onDismissFeedback = vi.fn();
    const instance = mount(CommandPill, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        listening: false,
        answerOpen: false,
        voiceBlockedReason: 'Voice model (small.q5_0) not downloaded. Open Settings -> Audio & Whisper.',
        aiBlockedReason: 'AI API key not set (Gemini). Open Settings -> AI Models.',
        dropFeedback: 'Voice model (small.q5_0) not downloaded. Open Settings -> Audio & Whisper.',
        onSnap: vi.fn(),
        onSnip: vi.fn(),
        onToggleMic,
        onCycleAudioMode: vi.fn(),
        onToggleAnswer: vi.fn(),
        onToggleClickThrough: vi.fn(),
        onOpenSettings,
        onHideAll: vi.fn(),
        onDismissFeedback,
      },
    });
    flushSync();

    const snapBtn = target.querySelector('button[title*="AI API key not set"]') as HTMLButtonElement;
    const micBtn = target.querySelector('button[title*="Voice model (small.q5_0) not downloaded"]') as HTMLButtonElement;
    expect(snapBtn.getAttribute('aria-disabled')).toBe('true');
    expect(micBtn.getAttribute('aria-disabled')).toBe('true');

    micBtn.click();
    expect(onToggleMic).toHaveBeenCalledTimes(1);

    const alert = target.querySelector('[role="alert"]') as HTMLElement;
    expect(alert.textContent).toContain('Voice model (small.q5_0) not downloaded');

    const settingsBtn = Array.from(alert.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Set in Settings')
    ) as HTMLButtonElement;
    settingsBtn.click();
    expect(onDismissFeedback).toHaveBeenCalledTimes(1);
    expect(onOpenSettings).toHaveBeenCalledTimes(1);

    unmount(instance);
    target.remove();
  });

  it('shows live auto-type countdown in AnswerDeck and customizable delay slider in SettingsDrawer', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onResumeAutoType = vi.fn();
    const onStopAutoType = vi.fn();
    const deck = mount(AnswerDeck, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        entries: [],
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'countdown', typedChars: 0, totalChars: 42, remainingSecs: 5 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onResumeAutoType,
        onStopAutoType,
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    expect(target.textContent).toContain('Starting in 5s');
    const skipBtn = target.querySelector('button[title="Start typing immediately"]') as HTMLButtonElement;
    skipBtn.click();
    expect(onResumeAutoType).toHaveBeenCalledTimes(1);

    const stopBtn = target.querySelector('button[title="End auto-typing (Esc)"]') as HTMLButtonElement;
    stopBtn.click();
    expect(onStopAutoType).toHaveBeenCalledTimes(1);

    unmount(deck);
    target.innerHTML = '';

    const onSave = vi.fn();
    const settingsUi = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        onSave,
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    const skillsTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Prompt & Profile')
    ) as HTMLButtonElement;
    skillsTab.click();
    flushSync();

    expect(target.textContent).toContain('Auto-Type Countdown (5s)');

    unmount(settingsUi);
    target.remove();
  });

  it('shows Experimental badges in Prompt & Profile and toggles Tap-to-Type snippet checkbox', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const settingsUi = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        onSave: vi.fn(),
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    const skillsTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Prompt & Profile')
    ) as HTMLButtonElement;
    skillsTab.click();
    flushSync();

    expect(target.textContent).toContain('Auto-Watch Screen Changes');
    expect(target.textContent).toContain('Tap-to-Type Mode');
    const expBadges = Array.from(target.querySelectorAll('span')).filter(
      (el) => el.textContent?.trim() === 'Experimental'
    );
    expect(expBadges.length).toBeGreaterThanOrEqual(2);

    unmount(settingsUi);
    target.innerHTML = '';

    const snippetCode = 'def solve():\n    return 42';
    const entries = [
      {
        id: '1',
        prompt: 'solve',
        source: 'screen' as const,
        skillId: 'dsa' as const,
        content: `\`\`\`python\n${snippetCode}\n\`\`\``,
        streaming: false,
        createdAt: Date.now(),
      },
    ];

    const hiddenDeck = mount(AnswerDeck, {
      target,
      props: {
        settings: { ...structuredClone(defaultSettings), typerTapEnabled: false },
        entries,
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'idle', typedChars: 0, totalChars: 0 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onStartTapType: vi.fn(),
        onStopAutoType: vi.fn(),
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();
    expect(target.querySelector('label[title*="Tap-to-Type"]')).toBeNull();
    unmount(hiddenDeck);
    target.innerHTML = '';

    const onStartTapType = vi.fn();
    const onStopAutoType = vi.fn();
    const enabledDeck = mount(AnswerDeck, {
      target,
      props: {
        settings: { ...structuredClone(defaultSettings), typerTapEnabled: true },
        entries,
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'idle', typedChars: 0, totalChars: 0 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onStartTapType,
        onStopAutoType,
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    const tapCheckbox = target.querySelector(
      'label[title*="Tap-to-Type"] input[type="checkbox"]'
    ) as HTMLInputElement;
    expect(tapCheckbox).not.toBeNull();
    expect(tapCheckbox.checked).toBe(false);
    tapCheckbox.click();
    flushSync();
    expect(onStartTapType).toHaveBeenCalledWith(snippetCode);

    unmount(enabledDeck);
    target.innerHTML = '';

    const activeTapDeck = mount(AnswerDeck, {
      target,
      props: {
        settings: { ...structuredClone(defaultSettings), typerTapEnabled: true },
        entries,
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'tap', typedChars: 3, totalChars: 20 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onStartTapType,
        onStopAutoType,
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    expect(target.textContent).toContain('Tap 3/20');
    const activeCheckbox = target.querySelector(
      'label[title*="Tap-to-Type"] input[type="checkbox"]'
    ) as HTMLInputElement;
    expect(activeCheckbox.checked).toBe(true);
    activeCheckbox.click();
    flushSync();
    expect(onStopAutoType).toHaveBeenCalledTimes(1);

    unmount(activeTapDeck);
    target.remove();
  });

  it('keeps Stealth / Private Mode checkbox in Settings rather than CommandPill and focuses chat input on focusFollowupTick', () => {
    const pillTarget = document.createElement('div');
    document.body.appendChild(pillTarget);

    const pill = mount(CommandPill, {
      target: pillTarget,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        listening: false,
        answerOpen: false,
        onSnap: vi.fn(),
        onSnip: vi.fn(),
        onToggleMic: vi.fn(),
        onCycleAudioMode: vi.fn(),
        onToggleAnswer: vi.fn(),
        onToggleClickThrough: vi.fn(),
        onOpenSettings: vi.fn(),
        onHideAll: vi.fn(),
      },
    });
    flushSync();

    const privateBtn = Array.from(pillTarget.querySelectorAll('button')).find((b) =>
      b.title.includes('Private Mode')
    );
    expect(privateBtn).toBeUndefined();

    unmount(pill);
    pillTarget.remove();

    const settingsTarget = document.createElement('div');
    document.body.appendChild(settingsTarget);
    const onSave = vi.fn();
    const settingsInstance = mount(SettingsDrawer, {
      target: settingsTarget,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        onSave,
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    const stealthTab = Array.from(settingsTarget.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Stealth & Keys')
    ) as HTMLButtonElement;
    stealthTab.click();
    flushSync();

    const stealthCheckbox = settingsTarget.querySelector(
      'input[type="checkbox"][data-stealth-toggle="excludeFromCapture"]'
    ) as HTMLInputElement;
    expect(stealthCheckbox).not.toBeNull();
    expect(stealthCheckbox.checked).toBe(true);
    stealthCheckbox.click();
    flushSync();
    expect(onSave).toHaveBeenCalledWith(
      expect.objectContaining({
        stealth: expect.objectContaining({ excludeFromCapture: false }),
      })
    );

    unmount(settingsInstance);
    settingsTarget.remove();

    const deckTarget = document.createElement('div');
    document.body.appendChild(deckTarget);
    const deck = mount(AnswerDeck, {
      target: deckTarget,
      props: {
        settings: structuredClone(defaultSettings),
        entries: [],
        activeIndex: 0,
        liveTranscript: null,
        focusFollowupTick: 1,
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    const input = deckTarget.querySelector('input[type="text"]') as HTMLInputElement;
    expect(document.activeElement).toBe(input);

    unmount(deck);
    deckTarget.remove();
  });

  it('renders UpdatePrompt on launch when an update is available and triggers Update Now / Later', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);
    const onUpdateNow = vi.fn();
    const onLater = vi.fn();

    const instance = mount(UpdatePrompt, {
      target,
      props: {
        update: {
          currentVersion: '2.0.2',
          latestVersion: '2.0.3',
          updateAvailable: true,
          releaseName: 'CrackIt v2.0.3',
          releaseNotes: 'Added stealth improvements and Ctrl+Shift+T.',
          releaseUrl: 'https://github.com/anshcodes22/just-crack-it.io/releases/tag/v2.0.3',
          assetName: 'CrackIt-amd64.deb',
          assetSizeBytes: 15_728_640,
          downloadUrl: 'https://github.com/anshcodes22/just-crack-it.io/releases/download/v2.0.3/CrackIt-amd64.deb',
          sha256: null,
        },
        onUpdateNow,
        onLater,
      },
    });
    flushSync();

    expect(target.textContent).toContain('Update Available');
    expect(target.textContent).toContain('v2.0.2');
    expect(target.textContent).toContain('v2.0.3');
    expect(target.textContent).toContain('Added stealth improvements');

    const updateBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Update Now')
    ) as HTMLButtonElement;
    const laterBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('Later')
    ) as HTMLButtonElement;

    updateBtn.click();
    laterBtn.click();
    expect(onUpdateNow).toHaveBeenCalledTimes(1);
    expect(onLater).toHaveBeenCalledTimes(1);

    unmount(instance);
    target.remove();
  });

  it('opens Scratch Notepad from toolbar, edits session text, and stages snapshot above chatbox', () => {
    const pillTarget = document.createElement('div');
    document.body.appendChild(pillTarget);
    const onToggleNotepad = vi.fn();

    const pill = mount(CommandPill, {
      target: pillTarget,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        listening: false,
        answerOpen: false,
        onSnap: vi.fn(),
        onSnip: vi.fn(),
        onToggleMic: vi.fn(),
        onCycleAudioMode: vi.fn(),
        onToggleAnswer: vi.fn(),
        onToggleNotepad,
        onToggleClickThrough: vi.fn(),
        onOpenSettings: vi.fn(),
        onHideAll: vi.fn(),
      },
    });
    flushSync();

    const notepadBtn = Array.from(pillTarget.querySelectorAll('button')).find((b) =>
      b.title.includes('Scratch Notepad')
    ) as HTMLButtonElement;
    expect(notepadBtn).toBeDefined();
    notepadBtn.click();
    expect(onToggleNotepad).toHaveBeenCalledTimes(1);

    unmount(pill);
    pillTarget.remove();

    const padTarget = document.createElement('div');
    document.body.appendChild(padTarget);
    const onChangeText = vi.fn();
    const pad = mount(NotepadWindow, {
      target: padTarget,
      props: {
        settings: structuredClone(defaultSettings),
        text: 'initial note',
        onChangeText,
        onCopyText: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    const textarea = padTarget.querySelector('textarea') as HTMLTextAreaElement;
    expect(textarea.value).toBe('initial note');
    textarea.value = 'pasted code';
    textarea.dispatchEvent(new Event('input', { bubbles: true }));
    expect(onChangeText).toHaveBeenCalledWith('pasted code');

    unmount(pad);
    padTarget.remove();

    const deckTarget = document.createElement('div');
    document.body.appendChild(deckTarget);
    const onSubmitFollowUp = vi.fn();
    const onClearStagedSnapshot = vi.fn();
    const deck = mount(AnswerDeck, {
      target: deckTarget,
      props: {
        settings: structuredClone(defaultSettings),
        entries: [],
        activeIndex: 0,
        liveTranscript: null,
        stagedSnapshot: {
          id: 'snap-1',
          source: 'screen',
          width: 1280,
          height: 720,
          dataUrl: 'data:image/jpeg;base64,/9j/4AAQ',
          ocrPreview: 'Two Sum problem',
        },
        onClearStagedSnapshot,
        onChangeIndex: vi.fn(),
        onSubmitFollowUp,
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    expect(deckTarget.querySelector('[data-staged-snapshot="snap-1"]')).not.toBeNull();
    const input = deckTarget.querySelector('input[type="text"]') as HTMLInputElement;
    input.value = 'Solve in O(n)';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    flushSync();
    expect(onSubmitFollowUp).toHaveBeenCalledWith('Solve in O(n)');

    const removeSnapBtn = Array.from(deckTarget.querySelectorAll('button')).find((b) =>
      b.title.includes('Remove attached snapshot')
    ) as HTMLButtonElement;
    removeSnapBtn.click();
    expect(onClearStagedSnapshot).toHaveBeenCalledTimes(1);

    unmount(deck);
    deckTarget.remove();
  });

  it('supports optional per-chat prompt and defaults to General when empty', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onSetSessionPrompt = vi.fn();
    const sessions = [
      { id: 'chat-1', title: 'Chat 1', createdAt: 1, updatedAt: 1, systemPrompt: '', entries: [] },
      { id: 'chat-2', title: 'Chat 2', createdAt: 2, updatedAt: 2, systemPrompt: 'Answer DSA in C++', entries: [] },
    ];

    const deck1 = mount(AnswerDeck, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        sessions,
        activeSessionId: 'chat-1',
        entries: [],
        activeIndex: 0,
        liveTranscript: null,
        onSetSessionPrompt,
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    const toggleBtn = target.querySelector('button[data-chat-prompt-toggle="true"]') as HTMLButtonElement;
    expect(toggleBtn.textContent).toContain('General');
    expect(target.textContent).toContain('General (no prompt)');

    const textarea = target.querySelector('textarea[data-chat-prompt-input="true"]') as HTMLTextAreaElement;
    textarea.value = 'Use Python for coding';
    textarea.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    const saveBtn = target.querySelector('button[data-chat-prompt-save="true"]') as HTMLButtonElement;
    saveBtn.click();
    expect(onSetSessionPrompt).toHaveBeenCalledWith('chat-1', 'Use Python for coding');

    unmount(deck1);
    target.innerHTML = '';

    const deck2 = mount(AnswerDeck, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        sessions,
        activeSessionId: 'chat-2',
        entries: [],
        activeIndex: 0,
        liveTranscript: null,
        onSetSessionPrompt,
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    const toggleBtn2 = target.querySelector('button[data-chat-prompt-toggle="true"]') as HTMLButtonElement;
    expect(toggleBtn2.textContent).toContain('Prompt');
    expect(target.textContent).toContain('Custom');

    const clearBtn = target.querySelector('button[data-chat-prompt-clear="true"]') as HTMLButtonElement;
    clearBtn.click();
    expect(onSetSessionPrompt).toHaveBeenCalledWith('chat-2', '');

    unmount(deck2);
    target.remove();
  });
});
