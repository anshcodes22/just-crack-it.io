import { describe, expect, it } from 'vitest';
import {
  applyAnswerDelta,
  matchChatSwitchShortcut,
  mergeBackendChats,
  stepChatSessionTarget,
  upsertAnswerInit,
} from './chatSync';
import type { ChatSession } from './types';

function baseSessions(): ChatSession[] {
  return [
    {
      id: 'default-chat',
      title: 'Chat 1',
      createdAt: 100,
      updatedAt: 100,
      entries: [],
    },
  ];
}

describe('chatSync cold-start & streaming resilience', () => {
  it('creates missing backend session on hud:answer-init instead of dropping first screenshot card', () => {
    const res = upsertAnswerInit(baseSessions(), 'default-chat', {
      sessionId: 'backend-uuid-1',
      requestId: 'req-1',
      prompt: 'Capturing screen and analyzing...',
      source: 'screen',
      skillId: 'dsa',
    });

    expect(res.activeChatId).toBe('backend-uuid-1');
    expect(res.activeIndex).toBe(0);
    const created = res.sessions.find((s) => s.id === 'backend-uuid-1');
    expect(created).toBeDefined();
    expect(created?.entries).toHaveLength(1);
    expect(created?.entries[0].prompt).toBe('Capturing screen and analyzing...');
    expect(created?.entries[0].streaming).toBe(true);
  });

  it('recovers and buffers streaming deltas even when hud:answer-init was missed', () => {
    const step1 = applyAnswerDelta(
      baseSessions(),
      'default-chat',
      0,
      {
        sessionId: 'backend-uuid-1',
        requestId: 'req-42',
        kind: 'chunk',
        text: 'Use two pointers ',
      },
      'dsa'
    );

    expect(step1.missedInit).toBe(true);
    expect(step1.activeChatId).toBe('backend-uuid-1');
    const session = step1.sessions.find((s) => s.id === 'backend-uuid-1');
    expect(session?.entries[0].content).toBe('Use two pointers ');
    expect(session?.entries[0].streaming).toBe(true);

    // Subsequent bootstrap/chats sync restores real OCR prompt without wiping local streamed chunks
    const merged = mergeBackendChats(
      step1.sessions,
      step1.activeChatId,
      step1.activeIndex,
      [
        {
          id: 'backend-uuid-1',
          title: 'Two Sum',
          createdAt: 100,
          updatedAt: 200,
          entries: [
            {
              id: 'req-42',
              prompt: 'Given an array of integers nums and an integer target...',
              source: 'screen',
              skillId: 'dsa',
              content: '',
              streaming: true,
              createdAt: 200,
            },
          ],
        },
      ],
      'backend-uuid-1'
    );

    expect(merged.sessions[0].entries[0].prompt).toContain('Given an array of integers');
    expect(merged.sessions[0].entries[0].content).toBe('Use two pointers ');
    expect(merged.sessions[0].entries[0].streaming).toBe(true);
  });

  it('preserves OCR prompt over loading placeholder on stale updates', () => {
    const seeded = upsertAnswerInit(baseSessions(), 'default-chat', {
      sessionId: 's1',
      requestId: 'req-1',
      prompt: 'Find median of two sorted arrays',
      source: 'screen',
      skillId: 'dsa',
      ocrElapsedMs: 140,
    });

    const stale = upsertAnswerInit(seeded.sessions, seeded.activeChatId, {
      sessionId: 's1',
      requestId: 'req-1',
      prompt: 'Capturing screen and analyzing...',
      source: 'screen',
      skillId: 'dsa',
    });

    const entry = stale.sessions.find((s) => s.id === 's1')?.entries[0];
    expect(entry?.prompt).toBe('Find median of two sorted arrays');
    expect(entry?.ocrElapsedMs).toBe(140);
  });

  it('does not resurrect a deleted session when allowCreateMissingSession is false', () => {
    const res = applyAnswerDelta(
      baseSessions(),
      'default-chat',
      0,
      {
        sessionId: 'deleted-session',
        requestId: 'req-99',
        kind: 'chunk',
        text: 'stray token',
      },
      'dsa',
      false
    );
    expect(res.sessions).toHaveLength(1);
    expect(res.activeChatId).toBe('default-chat');
    expect(res.missedInit).toBe(false);
  });

  it('matches Ctrl/Cmd+Shift+< and Ctrl/Cmd+Shift+> chat switch shortcuts', () => {
    expect(
      matchChatSwitchShortcut({
        isComposing: false,
        ctrlKey: true,
        metaKey: false,
        shiftKey: true,
        altKey: false,
        key: '<',
        code: 'Comma',
      })
    ).toBe(-1);

    expect(
      matchChatSwitchShortcut({
        isComposing: false,
        ctrlKey: true,
        metaKey: false,
        shiftKey: true,
        altKey: false,
        key: '>',
        code: 'Period',
      })
    ).toBe(1);

    expect(
      matchChatSwitchShortcut({
        isComposing: false,
        ctrlKey: false,
        metaKey: true,
        shiftKey: true,
        altKey: false,
        key: '<',
        code: 'Comma',
      })
    ).toBe(-1);

    expect(
      matchChatSwitchShortcut({
        isComposing: false,
        ctrlKey: true,
        metaKey: false,
        shiftKey: true,
        altKey: false,
        key: 'ArrowLeft',
        code: 'ArrowLeft',
      })
    ).toBe(-1);

    expect(
      matchChatSwitchShortcut({
        isComposing: false,
        ctrlKey: true,
        metaKey: false,
        shiftKey: true,
        altKey: false,
        key: 'ArrowRight',
        code: 'ArrowRight',
      })
    ).toBe(1);

    // Non-shifted Ctrl+, should not match chat switching (reserved for Settings).
    expect(
      matchChatSwitchShortcut({
        isComposing: false,
        ctrlKey: true,
        metaKey: false,
        shiftKey: false,
        altKey: false,
        key: ',',
        code: 'Comma',
      })
    ).toBe(0);

    // Alt or IME composition should be ignored.
    expect(
      matchChatSwitchShortcut({
        isComposing: false,
        ctrlKey: true,
        metaKey: false,
        shiftKey: true,
        altKey: true,
        key: '>',
        code: 'Period',
      })
    ).toBe(0);
    expect(
      matchChatSwitchShortcut({
        isComposing: true,
        ctrlKey: true,
        metaKey: false,
        shiftKey: true,
        altKey: false,
        key: '<',
        code: 'Comma',
      })
    ).toBe(0);
  });

  it('steps between chat sessions and clamps at boundaries', () => {
    const sessions: ChatSession[] = [
      { id: 'c1', title: 'Chat 1', createdAt: 1, updatedAt: 1, entries: [] },
      {
        id: 'c2',
        title: 'Chat 2',
        createdAt: 2,
        updatedAt: 2,
        entries: [
          { id: 'e1', prompt: 'p1', source: 'chat', skillId: 'dsa', content: 'a1', streaming: false, createdAt: 2 },
          { id: 'e2', prompt: 'p2', source: 'chat', skillId: 'dsa', content: 'a2', streaming: false, createdAt: 3 },
        ],
      },
      { id: 'c3', title: 'Chat 3', createdAt: 3, updatedAt: 3, entries: [] },
    ];

    expect(stepChatSessionTarget(sessions, 'c1', -1)).toBeNull();
    expect(stepChatSessionTarget(sessions, 'c1', 1)).toEqual({ sessionId: 'c2', activeIndex: 1 });
    expect(stepChatSessionTarget(sessions, 'c2', 1)).toEqual({ sessionId: 'c3', activeIndex: 0 });
    expect(stepChatSessionTarget(sessions, 'c3', 1)).toBeNull();
    expect(stepChatSessionTarget(sessions, 'c3', -1)).toEqual({ sessionId: 'c2', activeIndex: 1 });
  });
});
