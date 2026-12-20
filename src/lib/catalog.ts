import type { CodingLanguageMeta, LlmProviderId, SkillMeta } from './types';

export const CODING_LANGUAGES: readonly CodingLanguageMeta[] = [
  { id: 'cpp', label: 'C++', shortLabel: 'C++', shikiLang: 'cpp' },
  { id: 'python', label: 'Python', shortLabel: 'Py', shikiLang: 'python' },
  { id: 'java', label: 'Java', shortLabel: 'Java', shikiLang: 'java' },
  { id: 'javascript', label: 'JavaScript', shortLabel: 'JS', shikiLang: 'javascript' },
  { id: 'typescript', label: 'TypeScript', shortLabel: 'TS', shikiLang: 'typescript' },
  { id: 'c', label: 'C', shortLabel: 'C', shikiLang: 'c' },
  { id: 'go', label: 'Go', shortLabel: 'Go', shikiLang: 'go' },
  { id: 'rust', label: 'Rust', shortLabel: 'Rust', shikiLang: 'rust' },
  { id: 'csharp', label: 'C#', shortLabel: 'C#', shikiLang: 'csharp' },
  { id: 'kotlin', label: 'Kotlin', shortLabel: 'Kt', shikiLang: 'kotlin' },
  { id: 'swift', label: 'Swift', shortLabel: 'Swift', shikiLang: 'swift' },
  { id: 'php', label: 'PHP', shortLabel: 'PHP', shikiLang: 'php' },
  { id: 'ruby', label: 'Ruby', shortLabel: 'Rb', shikiLang: 'ruby' },
  { id: 'bash', label: 'Bash', shortLabel: 'Sh', shikiLang: 'bash' },
];

export const DEFAULT_SMART_ANSWER_PROMPT = `Read the question carefully and classify what is being asked before answering:

1. DSA / Algorithm / Coding Problem (when no other language is requested):
- Core intuition in 2-3 crisp bullets
- Optimal clean {lang} code with edge-case handling
- Exact Time & Space complexity

2. Backend, Frontend, SQL, DevOps, or Stack-Specific Question:
- Do NOT blindly force {lang}; use the language, framework, and architecture relevant to the question (e.g., Node.js, Express, Python, SQL, React, Go, etc.).

3. General / Conceptual / Everyday Question:
- Answer naturally, clearly, and helpfully like the Gemini app, without forcing DSA structure or {lang} code.`;

export const BUILTIN_SKILLS: readonly SkillMeta[] = [
  {
    id: 'dsa',
    name: 'DSA & Coding',
    shortLabel: 'DSA',
    description: 'DSA format in selected language; adapts to backend & general Q&A.',
    requiresCodeLanguage: true,
  },
  {
    id: 'system_design',
    name: 'System Design',
    shortLabel: 'Sys',
    description: 'Scalable architecture, bottlenecks, storage, and trade-offs.',
  },
  {
    id: 'sql',
    name: 'SQL & Data',
    shortLabel: 'SQL',
    description: 'Production queries, window functions, and schema indexing.',
  },
  {
    id: 'mcq',
    name: 'Quiz / MCQ',
    shortLabel: 'MCQ',
    description: 'Fastest accurate option selection with brief verification.',
    requiresCodeLanguage: false,
  },
  {
    id: 'behavioral',
    name: 'Behavioral (STAR)',
    shortLabel: 'STAR',
    description: 'Concise Situation-Task-Action-Result answers grounded in resume/JD.',
    requiresCodeLanguage: false,
  },
  {
    id: 'webdev',
    name: 'Web Dev & Debug',
    shortLabel: 'Web',
    description: 'Frontend/backend bugs, APIs, React/Svelte, CSS, and SQL fixes.',
    requiresCodeLanguage: true,
  },
  {
    id: 'general',
    name: 'General & Meeting',
    shortLabel: 'Gen',
    description: 'Direct answers, dictation help, and open-ended technical Q&A.',
  },
  {
    id: 'custom',
    name: 'Custom Prompt',
    shortLabel: 'Custom',
    description: 'User-authored system instruction profile.',
  },
];

export interface ProviderPresetMeta {
  id: LlmProviderId;
  name: string;
  defaultModel: string;
  requiresKey: boolean;
  defaultBaseUrl?: string;
  hint: string;
}

export const PROVIDER_PRESETS: readonly ProviderPresetMeta[] = [
  {
    id: 'gemini',
    name: 'Google Gemini',
    defaultModel: 'gemini-3.5-flash-lite',
    requiresKey: true,
    hint: 'Fast multimodal default via Google AI Studio key.',
  },
  {
    id: 'groq',
    name: 'Groq',
    defaultModel: 'openai/gpt-oss-120b',
    requiresKey: true,
    hint: 'Sub-300ms token generation & fast Whisper fallback.',
  },
  {
    id: 'openrouter',
    name: 'OpenRouter',
    defaultModel: 'openrouter/auto',
    requiresKey: true,
    hint: 'Access free and frontier models behind one BYOK key.',
  },
  {
    id: 'openai',
    name: 'OpenAI',
    defaultModel: 'gpt-4.1-mini',
    requiresKey: true,
    hint: 'Vision & reasoning fallback via OpenAI key.',
  },
  {
    id: 'anthropic',
    name: 'Anthropic Claude',
    defaultModel: 'claude-sonnet-4-20250514',
    requiresKey: true,
    hint: 'Deep coding and system design reasoning.',
  },
  {
    id: 'ollama',
    name: 'Ollama (Local)',
    defaultModel: 'qwen2.5-coder:7b',
    requiresKey: false,
    defaultBaseUrl: 'http://127.0.0.1:11434',
    hint: '100% offline local inference with zero API keys.',
  },
  {
    id: 'custom',
    name: 'OpenAI-Compatible',
    defaultModel: 'llama-3.3-70b-instruct',
    requiresKey: false,
    defaultBaseUrl: 'http://127.0.0.1:1234/v1',
    hint: 'Meta, DeepSeek, LM Studio, or vLLM compatible endpoint.',
  },
];

export interface ShortcutMeta {
  keys: string;
  action: string;
}

export const GLOBAL_SHORTCUTS: readonly ShortcutMeta[] = [
  { keys: 'Ctrl+Shift+S', action: 'Snap full screen & solve' },
  { keys: 'Ctrl+Shift+A', action: 'Snip screen area & solve' },
  { keys: 'Ctrl+Shift+V', action: 'Hide / show CrackIt' },
  { keys: 'Alt+A', action: 'Click through overlay toggle' },
  { keys: 'Alt+R', action: 'Start / stop voice listening' },
  { keys: 'Ctrl+Shift+C', action: 'Open / close Chat box' },
  { keys: 'Ctrl+Shift+T', action: 'Select chat text box' },
  { keys: 'Ctrl+Shift+N', action: 'Create new chat tab' },
  { keys: 'Ctrl+Shift+< / ←', action: 'Previous chat tab' },
  { keys: 'Ctrl+Shift+> / →', action: 'Next chat tab' },
  { keys: 'Ctrl+Alt+N', action: 'Open / close Scratch Notepad' },
  { keys: 'Ctrl+Shift+M', action: 'Toggle MCQ mode (option only)' },
  { keys: 'Ctrl+Shift+P', action: 'Toggle Coding mode (code only)' },
  { keys: 'Ctrl+,', action: 'Open / close Settings' },
  { keys: 'Ctrl+Alt+Q', action: 'Hide everything & clear session' },
  { keys: 'Esc', action: 'Stop auto-typing or cancel snip' },
];

export function findSkill(skillId: string): SkillMeta {
  return BUILTIN_SKILLS.find((s) => s.id === skillId) ?? BUILTIN_SKILLS[0];
}

export function findLanguage(languageId: string): CodingLanguageMeta {
  return CODING_LANGUAGES.find((l) => l.id === languageId) ?? CODING_LANGUAGES[0];
}
