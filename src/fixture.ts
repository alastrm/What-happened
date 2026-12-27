import { systemLanguage } from "./locale";
import type { Api, Entry, Range, Filter, Cell, Language } from "./ipc";
const startedAt = new Date().toISOString();
const now = new Date(startedAt);
const elapsed = now.getTime() - new Date(now).setHours(0, 0, 0, 0);
const rows: Entry[] = Array.from({ length: 60 }, (_, i) => {
  const system = i % 4 !== 1;
  const provider = [
    "Sample Service",
    "Application Error",
    "Kernel-Power",
    "DistributedCOM",
    "Service Control Manager",
    "Application Hang",
    "EventLog",
    "WHEA-Logger",
  ][i % 8];
  const occurredAt = new Date(
    now.getTime() - Math.floor((elapsed * (i + ((i * 37) % 59) / 60)) / 60),
  ).toISOString();
  return {
    id: String(60 - i),
    occurredAt,
    ingestedAt: startedAt,
    category: system ? "system" : "applications",
    severity:
      i % 29 === 2
        ? "critical"
        : i % 5 === 0
          ? "warning"
          : system
            ? "info"
            : "error",
    title: "Sample event · " + provider + " · Event " + i,
    provider,
    channel: system ? "System" : "Application",
    sourceEventId: i,
    sourceRecordId: String(i + 1),
    source: "windows_event_log",
    kind: "windows.event",
    metadata: {
      publisherPid: null,
      level: i % 29 === 2 ? 1 : i % 5 === 0 ? 3 : system ? 4 : 2,
      activityId: null,
    },
  };
});
const interval = ({ from, to }: Range) =>
  rows.filter((e) => e.occurredAt >= from && e.occurredAt < to);
const matching = (f: Filter) =>
  interval(f).filter(
    (e) =>
      (!f.category || f.category === e.category) &&
      (!f.severity || e.severity === f.severity) &&
      e.title.toLowerCase().includes(f.search?.toLowerCase() ?? ""),
  );
export const fixture: Api = {
  async language() {
    const stored = localStorage.getItem("fixtureLanguage");
    return stored === "ru" || stored === "en" ? stored : systemLanguage();
  },
  async setLanguage(l: Language) {
    localStorage.setItem("fixtureLanguage", l);
  },
  async histogram(f) {
    const from = Date.parse(f.from),
      span = Date.parse(f.to) - from;
    const cells: Cell[] = [];
    for (const e of matching(f)) {
      const bin = Math.floor(((Date.parse(e.occurredAt) - from) * 96) / span);
      const cell = cells.find(([b, s]) => b === bin && s === e.severity);
      if (cell) cell[2]++;
      else cells.push([bin, e.severity, 1]);
    }
    return cells;
  },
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
      warnings: all.filter((e) => e.severity === "warning").length,
      critical: all.filter((e) => e.severity === "critical").length,
      hasHistory: true,
      hasGaps: false,
    };
  },
  async gaps() {
    return [];
  },
  async list(f) {
    const matches = matching(f).filter(
      (e) => !f.cursor || Number(e.id) < Number(f.cursor.id),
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
