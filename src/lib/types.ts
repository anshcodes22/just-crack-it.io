export type HudWindowLabel =
  | 'pill'
  | 'answer'
  | 'snipper'
  | 'settings'
  | 'onboarding'
  | 'updater'
  | 'notepad'
  | 'mcq'
  | 'coding';

export type AppMode = 'normal' | 'mcq' | 'coding';

export interface ModeOutputPayload {
  text: string;
  loading: boolean;
  error?: string | null;
}

export type AudioSourceMode = 'mic' | 'loopback' | 'dual';

export type LlmProviderId =
  | 'gemini'
  | 'groq'
  | 'openrouter'
  | 'openai'
  | 'anthropic'
  | 'ollama'
  | 'custom';

export type SttEngineMode = 'local_whisper' | 'groq_whisper' | 'deepgram' | 'azure_rest';

export type WhisperModelId = 'base.en.q5_1' | 'small.q5_0' | 'large-v3-turbo-q5_0';

export interface StealthConfig {
  excludeFromCapture: boolean;
  nonActivating: boolean;
  opaqueMode: boolean;
  clickThrough: boolean;
  lockCursor: boolean;
  opacity: number;
}

export interface StealthStatus {
  captureExcluded: boolean;
  nonActivating: boolean;
  layeredStripped: boolean;
  summary: string;
}

export interface HudVisibilitySnapshot {
  appMode?: AppMode;
  hudVisible: boolean;
  answerOpen: boolean;
  settingsOpen: boolean;
  snipperOpen: boolean;
  onboardingOpen: boolean;
  updaterOpen?: boolean;
  notepadOpen?: boolean;
  focusUnlocked: boolean;
}

export interface StagedSnapshot {
  id: string;
  source: 'screen' | 'snip';
  width: number;
  height: number;
  dataUrl: string;
  ocrPreview?: string;
}

export interface PlatformInfo {
  os: string;
  stealth: StealthStatus;
}

export interface CodingLanguageMeta {
  id: string;
  label: string;
  shortLabel: string;
  shikiLang: string;
}

export interface SkillMeta {
  id: string;
  name: string;
  shortLabel: string;
  description: string;
  requiresCodeLanguage?: boolean;
}

export interface ProviderRoute {
  provider: LlmProviderId;
  model: string;
  baseUrl?: string;
  enabled: boolean;
}

export interface AnswerEntry {
  id: string;
  prompt: string;
  source: 'screen' | 'snip' | 'voice' | 'chat';
  skillId: string;
  provider?: string;
  model?: string;
  latencyMs?: number;
  ocrElapsedMs?: number;
  content: string;
  streaming: boolean;
  error?: string;
  createdAt: number;
}

export interface ChatSession {
  id: string;
  title: string;
  systemPrompt?: string;
  createdAt: number;
  updatedAt: number;
  entries: AnswerEntry[];
}

export interface ChatStorePayload {
  sessions: ChatSession[];
  activeSessionId: string;
}

export interface GitHubRepoStats {
  stars: number;
  downloads: number;
  forks: number;
  repoUrl: string;
}

export interface TranscriptLine {
  id: string;
  speaker: 'you' | 'interviewer';
  text: string;
  timestamp: number;
  isFinal: boolean;
}

export interface StreamDelta {
  sessionId?: string;
  requestId: string;
  kind: 'start' | 'chunk' | 'done' | 'error';
  provider?: string;
  model?: string;
  text?: string;
  error?: string;
  latencyMs?: number;
}

export interface WhisperModelSpec {
  id: WhisperModelId;
  filename: string;
  url: string;
  approxMb: number;
  installed: boolean;
}

export interface ModelDownloadProgress {
  modelId: WhisperModelId;
  downloadedBytes: number;
  totalBytes?: number;
  percent: number;
  done: boolean;
  status: 'downloading' | 'paused' | 'cancelled' | 'error' | 'done';
  error?: string | null;
}

export interface LogEntry {
  id: number;
  timestampMs: number;
  level: string;
  source: string;
  message: string;
}

export interface CandidateProfile {
  resumeSummary: string;
  targetRole: string;
  jobDescription: string;
}

export interface CaptureRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface AnswerInitPayload {
  sessionId?: string;
  requestId: string;
  prompt: string;
  source: 'screen' | 'snip' | 'voice' | 'chat';
  skillId: string;
  ocrElapsedMs?: number;
}

export interface TyperStatusPayload {
  state: 'idle' | 'countdown' | 'typing' | 'paused' | 'tap' | 'done' | 'cancelled';
  typedChars: number;
  totalChars: number;
  remainingSecs?: number | null;
}

export interface AppSettings {
  appMode?: AppMode;
  codingLanguage: string;
  activeSkill: string;
  customAnswerPrompt?: string;
  audioSourceMode: AudioSourceMode;
  sttEngine: SttEngineMode;
  whisperModel: WhisperModelId;
  whisperLanguage: string;
  vadSilenceMs: number;
  ocrPreferTextFastPath: boolean;
  liveWatchEnabled: boolean;
  liveWatchIntervalMs: number;
  stealth: StealthConfig;
  windowGapPx: number;
  routes: ProviderRoute[];
  typerWpm: number;
  typerTrimIndent: boolean;
  typerDelaySecs: number;
  typerTapEnabled: boolean;
  shortcuts?: Record<string, string>;
  onboardingCompleted: boolean;
}

export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseName: string;
  releaseNotes: string;
  releaseUrl: string;
  publishedAt?: string | null;
  assetName?: string | null;
  assetSizeBytes?: number | null;
  downloadUrl?: string | null;
  sha256?: string | null;
}

export interface UpdateDownloadProgress {
  downloadedBytes: number;
  totalBytes?: number | null;
  percent: number;
  stage: 'downloading' | 'verifying' | 'installing';
  message: string;
}
