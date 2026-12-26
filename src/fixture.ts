import type { Api, Entry, Range } from "./ipc";
const startedAt = new Date().toISOString();
const rows: Entry[] = Array.from({ length: 60 }, (_, i) => {
  const system = i % 2 === 0;
  const provider = system ? "Sample Service" : "Sample Application";
  const occurredAt = new Date(Date.now() - i * 60000).toISOString();
  return {
    id: String(60 - i),
    occurredAt,
    ingestedAt: startedAt,
    category: system ? "system" : "applications",
    severity: system ? "warning" : "error",
    title: "Sample event · " + provider + " · Event " + i,
    provider,
    channel: system ? "System" : "Application",
    sourceEventId: i,
    sourceRecordId: String(i + 1),
    source: "windows_event_log",
    kind: "windows.event",
    metadata: { publisherPid: null, level: system ? 3 : 2, activityId: null },
  };
});
const interval = ({ from, to }: Range) =>
  rows.filter((e) => e.occurredAt >= from && e.occurredAt < to);
export const fixture: Api = {
  async status() {
    return {
      state: "stopped",
      mode: "fixture",
      sources: [],
      startedAt,
      storageError: false,
    };
  },
  async summary(r) {
    const all = interval(r);
    const errors = all.filter((e) => e.severity === "error").length;
    return {
      count: all.length,
      errors,
      warnings: all.length - errors,
      critical: 0,
      hasHistory: true,
      hasGaps: false,
    };
  },
  async gaps() {
    return [];
  },
  async list(f) {
    const matches = interval(f).filter(
      (e) =>
        (!f.category || f.category === e.category) &&
        (!f.severity || e.severity === f.severity) &&
        e.title.toLowerCase().includes(f.search?.toLowerCase() ?? "") &&
        (!f.cursor || Number(e.id) < Number(f.cursor.id)),
    );
    const items = matches.slice(0, f.limit ?? 50);
    const last = items.at(-1);
    return {
      items,
      nextCursor:
        last && matches.length > items.length
          ? { occurredAtMs: Date.parse(last.occurredAt), id: last.id }
          : null,
    };
  },
  async detail(id) {
    const row = rows.find((e) => e.id === id);
    if (!row) throw Error("not_found");
    return row;
  },
  async subscribe() {
    return () => {};
  },
};
