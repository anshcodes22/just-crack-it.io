import type {
  AnswerEntry,
  AnswerInitPayload,
  ChatSession,
  StreamDelta,
} from './types';

export interface ChatSyncResult {
  sessions: ChatSession[];
  activeChatId: string;
  activeIndex: number;
  missedInit?: boolean;
}

const PLACEHOLDER_PROMPT_TEXT = 'Analyzing...';

function preferPrompt(incoming: string, existing: string): string {
  const trimmedIncoming = incoming.trim();
  const trimmedExisting = existing.trim();
  if (!trimmedIncoming || trimmedIncoming === PLACEHOLDER_PROMPT_TEXT) {
    return trimmedExisting || incoming;
  }
  if (
    trimmedIncoming.startsWith('Capturing ') &&
    trimmedExisting &&
    !trimmedExisting.startsWith('Capturing ') &&
    trimmedExisting !== PLACEHOLDER_PROMPT_TEXT
  ) {
    return existing;
  }
  return incoming;
}

export function upsertAnswerInit(
  sessions: ChatSession[],
  activeChatId: string,
  init: AnswerInitPayload
): ChatSyncResult {
  const targetId = init.sessionId || activeChatId;
  const existingSession = sessions.find((s) => s.id === targetId);

  if (!existingSession) {
    const entry: AnswerEntry = {
      id: init.requestId,
      prompt: init.prompt,
      source: init.source,
      skillId: init.skillId,
      ocrElapsedMs: init.ocrElapsedMs,
      content: '',
      streaming: true,
      createdAt: Date.now(),
    };
    const nextSession: ChatSession = {
      id: targetId,
      title: 'Chat',
      createdAt: Date.now(),
      updatedAt: Date.now(),
      entries: [entry],
    };
    return {
      sessions: [...sessions, nextSession],
      activeChatId: targetId,
      activeIndex: 0,
    };
  }

  let nextActiveIndex = Math.max(0, existingSession.entries.length - 1);
  const nextSessions = sessions.map((session) => {
    if (session.id !== targetId) return session;
    const existingIdx = session.entries.findIndex((e) => e.id === init.requestId);
    if (existingIdx !== -1) {
      const prev = session.entries[existingIdx];
      const updated: AnswerEntry = {
        ...prev,
        prompt: preferPrompt(init.prompt, prev.prompt),
        source: init.source,
        skillId: init.skillId,
        ocrElapsedMs: init.ocrElapsedMs ?? prev.ocrElapsedMs,
        streaming: true,
        error: undefined,
      };
      nextActiveIndex = existingIdx;
      return {
        ...session,
        entries: session.entries.map((item, i) => (i === existingIdx ? updated : item)),
      };
    }

    const entry: AnswerEntry = {
      id: init.requestId,
      prompt: init.prompt,
      source: init.source,
      skillId: init.skillId,
      ocrElapsedMs: init.ocrElapsedMs,
      content: '',
      streaming: true,
      createdAt: Date.now(),
    };
    const nextEntries = [...session.entries, entry];
    nextActiveIndex = nextEntries.length - 1;
    return {
      ...session,
      entries: nextEntries,
    };
  });

  return {
    sessions: nextSessions,
    activeChatId: targetId,
    activeIndex: nextActiveIndex,
  };
}

export function applyAnswerDelta(
  sessions: ChatSession[],
  activeChatId: string,
  activeIndex: number,
  delta: StreamDelta,
  fallbackSkillId: string,
  allowCreateMissingSession = true
): ChatSyncResult {
  const targetId = delta.sessionId || activeChatId;
  let workingSessions = sessions;
  let missedInit = false;
  let nextActiveIndex = activeIndex;
  let nextActiveChatId = activeChatId;

  if (!workingSessions.some((s) => s.id === targetId)) {
    if (!allowCreateMissingSession) {
      return { sessions, activeChatId, activeIndex, missedInit: false };
    }
    missedInit = true;
    nextActiveChatId = targetId;
    workingSessions = [
      ...workingSessions,
      {
        id: targetId,
        title: 'Chat',
        createdAt: Date.now(),
        updatedAt: Date.now(),
        entries: [],
      },
    ];
  }

  const nextSessions = workingSessions.map((session) => {
    if (session.id !== targetId) return session;
    let idx = session.entries.findIndex((e) => e.id === delta.requestId);
    let currentEntries = session.entries;

    if (idx === -1) {
      if (delta.kind === 'done' || delta.kind === 'error') {
        return session;
      }
      missedInit = targetId === nextActiveChatId;
      const stub: AnswerEntry = {
        id: delta.requestId,
        prompt: PLACEHOLDER_PROMPT_TEXT,
        source: 'screen',
        skillId: fallbackSkillId,
        content: '',
        streaming: true,
        createdAt: Date.now(),
      };
      currentEntries = [...session.entries, stub];
      idx = currentEntries.length - 1;
      if (targetId === nextActiveChatId) {
        nextActiveIndex = idx;
      }
    }

    const target = currentEntries[idx];
    const next: AnswerEntry = { ...target };
    if (delta.kind === 'start') {
      next.provider = delta.provider;
      next.model = delta.model;
      next.streaming = true;
    } else if (delta.kind === 'chunk' && delta.text) {
      next.content += delta.text;
      next.streaming = true;
      next.latencyMs = delta.latencyMs ?? next.latencyMs;
    } else if (delta.kind === 'done') {
      next.streaming = false;
      next.latencyMs = delta.latencyMs ?? next.latencyMs;
    } else if (delta.kind === 'error') {
      next.streaming = false;
      next.error = delta.error ?? 'Unknown AI error';
    }

    return {
      ...session,
      entries: currentEntries.map((item, i) => (i === idx ? next : item)),
    };
  });

  return {
    sessions: nextSessions,
    activeChatId: nextActiveChatId,
    activeIndex: nextActiveIndex,
    missedInit,
  };
}

export function mergeBackendChats(
  localSessions: ChatSession[],
  localActiveId: string,
  localActiveIndex: number,
  incomingSessions: ChatSession[],
  incomingActiveId?: string,
  options?: { jumpToLatestOnChange?: boolean }
): ChatSyncResult {
  if (!incomingSessions || incomingSessions.length === 0) {
    return {
      sessions: localSessions,
      activeChatId: localActiveId,
      activeIndex: localActiveIndex,
    };
  }

  const localById = new Map(localSessions.map((s) => [s.id, s]));
  const mergedSessions = incomingSessions.map((incoming) => {
    const local = localById.get(incoming.id);
    if (!local) return incoming;

    const localEntriesById = new Map(local.entries.map((e) => [e.id, e]));
    const incomingIds = new Set(incoming.entries.map((e) => e.id));

    const mergedEntries = incoming.entries.map((inc) => {
      const loc = localEntriesById.get(inc.id);
      if (!loc) return inc;
      const keepLocalStream =
        loc.streaming && inc.streaming && !inc.error && loc.content.length > inc.content.length;
      return {
        ...inc,
        prompt: preferPrompt(inc.prompt, loc.prompt),
        provider: keepLocalStream ? (loc.provider ?? inc.provider) : inc.provider,
        model: keepLocalStream ? (loc.model ?? inc.model) : inc.model,
        latencyMs: keepLocalStream ? (loc.latencyMs ?? inc.latencyMs) : inc.latencyMs,
        ocrElapsedMs: inc.ocrElapsedMs ?? loc.ocrElapsedMs,
        content: keepLocalStream ? loc.content : inc.content,
      };
    });

    for (const loc of local.entries) {
      if (loc.streaming && !incomingIds.has(loc.id)) {
        mergedEntries.push(loc);
      }
    }

    return {
      ...incoming,
      entries: mergedEntries,
    };
  });

  const resolvedActiveId =
    (incomingActiveId && mergedSessions.some((s) => s.id === incomingActiveId)
      ? incomingActiveId
      : mergedSessions[0].id) || localActiveId;

  const prevActiveCount = localById.get(localActiveId)?.entries.length ?? 0;
  const nextActive = mergedSessions.find((s) => s.id === resolvedActiveId);
  const nextCount = nextActive?.entries.length ?? 0;
  const sessionChanged = resolvedActiveId !== localActiveId;
  const grew = nextCount > prevActiveCount;
  const jump =
    options?.jumpToLatestOnChange === true || sessionChanged || grew || localActiveIndex >= nextCount;
  const nextActiveIndex = jump
    ? Math.max(0, nextCount - 1)
    : Math.max(0, Math.min(localActiveIndex, Math.max(0, nextCount - 1)));

  return {
    sessions: mergedSessions,
    activeChatId: resolvedActiveId,
    activeIndex: nextActiveIndex,
  };
}

/**
 * Maps `Ctrl/Cmd+Shift+<` / `Ctrl/Cmd+Shift+ArrowLeft` and `Ctrl/Cmd+Shift+>` / `Ctrl/Cmd+Shift+ArrowRight`
 * keyboard events to `-1` (prev) or `1` (next).
 */
export function matchChatSwitchShortcut(
  e: Pick<KeyboardEvent, 'isComposing' | 'ctrlKey' | 'metaKey' | 'shiftKey' | 'altKey' | 'key' | 'code'>
): -1 | 0 | 1 {
  if (e.isComposing) return 0;
  if (!(e.ctrlKey || e.metaKey) || !e.shiftKey || e.altKey) return 0;
  if (e.key === '<' || e.key === 'ArrowLeft' || e.code === 'ArrowLeft' || (e.code === 'Comma' && e.key !== '>')) {
    return -1;
  }
  if (e.key === '>' || e.key === 'ArrowRight' || e.code === 'ArrowRight' || (e.code === 'Period' && e.key !== '<')) {
    return 1;
  }
  return 0;
}

/**
 * Resolves the target chat session and entry index when stepping by `delta` (`-1` or `1`).
 */
export function stepChatSessionTarget(
  sessions: readonly ChatSession[],
  activeChatId: string,
  delta: -1 | 1
): { sessionId: string; activeIndex: number } | null {
  if (sessions.length <= 1) return null;
  const currentIdx = sessions.findIndex((s) => s.id === activeChatId);
  const resolvedIdx = currentIdx >= 0 ? currentIdx : sessions.length - 1;
  const target = sessions[resolvedIdx + delta];
  if (!target) return null;
  return {
    sessionId: target.id,
    activeIndex: Math.max(0, target.entries.length - 1),
  };
}
