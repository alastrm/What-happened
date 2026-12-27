import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const categories = [
  "system",
  "applications",
  "devices",
  "audio",
] as const;
export const severities = [
  "critical",
  "error",
  "warning",
  "info",
  "unknown",
] as const;
type Category = (typeof categories)[number];
export type Severity = (typeof severities)[number];
type Health =
  "recording" | "starting" | "degraded" | "unavailable" | "stopped" | "paused";
export interface Entry {
  id: string;
  occurredAt: string;
  ingestedAt: string;
  category: Category;
  severity: Severity;
  provider: string;
  title: string;
  channel: string;
  sourceEventId: number;
  sourceRecordId: string;
  source: "windows_event_log" | "device_notification" | "audio_endpoint";
  kind: string;
  metadata: {
    deviceName?: string | null;
    deviceClass?: string | null;
    endpointState?: string;
    direction?: string;
    role?: string;
    previousKnown?: boolean;
    previousId?: string | null;
    previousName?: string | null;
    currentId?: string | null;
    publisherPid?: number | null;
    level?: number | null;
    activityId?: string | null;
  };
}
export interface Status {
  mode: "live" | "fixture";
  state: Health;
  startedAt: string;
  storageError: boolean;
  sources: {
    sourceKey: string;
    state: Health;
    lastSuccessAt: string | null;
    lastErrorCode: string | null;
  }[];
}
export interface Summary {
  count: number;
  warnings: number;
  errors: number;
  critical: number;
  hasHistory: boolean;
  hasGaps: boolean;
}
export interface Gap {
  sourceKey: string;
  detectedAt: string;
  reasonCode: string;
  startedAt?: string | null;
}
export interface Range {
  from: string;
  to: string;
}
export interface Cursor {
  occurredAtMs: number;
  id: string;
}
export interface Filter extends Range {
  category?: Category;
  severity?: Severity;
  search?: string;
  cursor?: Cursor;
  limit?: number;
}
export interface Page {
  items: Entry[];
  nextCursor: Cursor | null;
}
export type Language = "en" | "ru";
export type Cell = [number, Severity, number];
export interface Api {
  language?(): Promise<Language>;
  setLanguage?(language: Language): Promise<void>;
  histogram(filter: Filter): Promise<Cell[]>;
  toggleRecording?(): Promise<void>;
  quit?(): Promise<void>;
  status(): Promise<Status>;
  summary(range: Range): Promise<Summary>;
  gaps(range: Range): Promise<Gap[]>;
  list(filter: Filter): Promise<Page>;
  detail(id: string): Promise<Entry>;
  subscribe(fn: () => void, statusChanged: () => void): Promise<() => void>;
}
export const native: Api = {
  language: () => invoke("get_language"),
  setLanguage: (language) => invoke("set_language", { language }),
  histogram: (filter) => invoke("histogram", { filter }),
  toggleRecording: () => invoke("toggle_recording"),
  quit: () => invoke("quit_app"),
  status: () => invoke("get_recorder_status"),
  summary: (range) => invoke("get_summary", { ...range }),
  gaps: (range) => invoke("get_collection_gaps", { ...range }),
  list: (filter) => invoke("list_events", { filter }),
  detail: (id) => invoke("get_event", { id }),
  async subscribe(fn, statusChanged) {
    const stop = await listen("events-changed", fn);
    try {
      const stopStatus = await listen("recorder-status-changed", statusChanged);
      return () => {
        stop();
        stopStatus();
      };
    } catch (error) {
      stop();
      throw error;
    }
  },
};
