import { Fragment, useEffect, useRef, useState } from "react";
import {
  categories,
  severities,
  type Api,
  type Cursor,
  type Entry,
  type Filter,
  type Gap,
  type Page,
  type Status,
  type Summary,
} from "./ipc";

const local = (date: Date) =>
  new Date(date.getTime() - date.getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 16);
export function today(d = new Date()) {
  const start = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const end = new Date(start);
  end.setDate(start.getDate() + 1);
  return {
    from: local(start),
    to: local(end),
    search: "",
    category: "",
    severity: "",
  };
}
const stamp = (time: string) =>
  new Date(time).toLocaleString(undefined, {
    dateStyle: "medium",
    timeStyle: "long",
  });
const day = (e: Entry) =>
  new Date(e.occurredAt).toLocaleDateString(undefined, { dateStyle: "full" });
const clock = (e: Entry) =>
  new Date(e.occurredAt).toLocaleTimeString(undefined, { hour12: false });
type Form = ReturnType<typeof today>;
function query(form: Form): Filter {
  const from = new Date(form.from),
    to = new Date(form.to);
  if (!(from < to) || local(from) !== form.from || local(to) !== form.to)
    throw Error("range");
  return {
    from: from.toISOString(),
    to: to.toISOString(),
    category: categories.find((c) => c === form.category),
    severity: severities.find((s) => s === form.severity),
    search: form.search.trim(),
  };
}

function Evidence({ event: e, nearby }: { event: Entry; nearby: () => void }) {
  return (
    <aside aria-label="Event details">
      <h2>Event details</h2>
      <h3>{e.title}</h3>
      <button onClick={nearby}>Show nearby events</button>
      <dl>
        {Object.entries({
          "Local time": stamp(e.occurredAt),
          "Source time (UTC)": e.occurredAt,
          "Ingested (UTC)": e.ingestedAt,
          Source: e.source === "windows_event_log" ? "Windows Event Log" : e.provider,
          Severity: e.severity,
          ...(e.source === "windows_event_log" ? {
            Channel: e.channel, Provider: e.provider, "Event ID": e.sourceEventId,
            "Record ID": e.sourceRecordId, "Source level": e.metadata.level,
            "Publisher PID": e.metadata.publisherPid, "Activity ID": e.metadata.activityId,
          } : {
            "Device or endpoint ID": e.sourceRecordId || "None",
            "Device name": e.metadata.deviceName,
            ...(e.metadata.deviceClass ? { "Device class": e.metadata.deviceClass } : {}),
            ...(e.metadata.direction ? {
              Direction: e.metadata.direction, Role: e.metadata.role,
              "Previous endpoint": e.metadata.previousKnown ? e.metadata.previousName ?? e.metadata.previousId ?? "None" : "Unknown",
              "Current endpoint": e.metadata.deviceName ?? e.metadata.currentId ?? "None",
            } : {}),
            ...(e.metadata.endpointState ? { State: e.metadata.endpointState } : {}),
          }),
        }).map(([k, v]) => (
          <div key={k}>
            <dt>{k}</dt>
            <dd>{v ?? "Unknown"}</dd>
          </div>
        ))}
      </dl>
      {e.source === "windows_event_log" && <p>
        The publisher PID identifies the reporting process. The affected process
        is unknown.
      </p>}

      <p>
        Within about five minutes, across recorded sources. Timing alone does not
        establish a cause.
      </p>
    </aside>
  );
}

function Coverage({
  status,
  gaps,
  hasGaps,
}: {
  status?: Status;
  gaps: Gap[];
  hasGaps: boolean;
}) {
  return (
    <details>
      <summary>Source coverage{hasGaps ? " · Gaps recorded" : ""}</summary>
      <p>
        Selected System and Application warnings, errors and critical events,
        plus USB and Core Audio changes received while recording. Closing the window keeps recording. Use the tray menu to pause or quit.
      </p>
      <p>
        First import covers up to 24 hours and 2,500 entries per channel.
        History expires after 30 days or 100,000 events.
      </p>
      {status?.sources.map((s) => (
        <p key={s.sourceKey}>
          <strong>
            {s.sourceKey} · {s.state}
          </strong>{" "}
          {s.lastErrorCode} · Last successful connection or write{" "}
          {s.lastSuccessAt ? stamp(s.lastSuccessAt) : "unknown"}
        </p>
      ))}
      <p>
        Latest gaps overlapping this range (up to 50). Some gaps have unknown bounds.
      </p>
      {gaps.length ? (
        gaps.map((g, i) => (
          <div key={i}>
            {stamp(g.detectedAt)} · {g.sourceKey} ·{" "}
            {g.reasonCode.replaceAll("_", " ")}{g.startedAt && ` · From ${stamp(g.startedAt)} to ${stamp(g.detectedAt)}`}
          </div>
        ))
      ) : (
        <p>
          {hasGaps
            ? "Gaps were detected outside this range."
            : "No reported gaps in this range."}
        </p>
      )}
    </details>
  );
}

export function App({ api, demo = false }: { api: Api; demo?: boolean }) {
  const [form, setForm] = useState(() => today());
  const [recordingError, setRecordingError] = useState(false);
  const [quitError, setQuitError] = useState(false);
  const [filter, setFilter] = useState(() => query(form));
  const [history, setHistory] = useState<(Cursor | undefined)[]>([]);
  const [data, setData] = useState<{
    page: Page;
    summary: Summary;
    gaps: Gap[];
  }>();
  const [status, setStatus] = useState<Status>();
  const [error, setError] = useState("");
  const [invalid, setInvalid] = useState(false);
  const [statusError, setStatusError] = useState(false);
  const [notificationError, setNotificationError] = useState(false);
  const [listening, setListening] = useState(false);
  const [changed, setChanged] = useState(false);
  const [busy, setBusy] = useState(true);
  const [selected, setSelected] = useState<Entry>();
  const [detailError, setDetailError] = useState(false);
  const selection = useRef(0);
  const list = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let active = true;
    let sequence = 0;
    const check = () => {
      const request = ++sequence;
      return api
        .status()
        .then((s) => {
          if (active && request === sequence) {
            setStatus((old) =>
              JSON.stringify(old) === JSON.stringify(s) ? old : s,
            );
            setStatusError(false);
          }
        })
        .catch(() => {
          if (active && request === sequence) {
            setStatus(undefined);
            setStatusError(true);
          }
        });
    };
    const timer = setInterval(check, 60000);
    const subscription = api
      .subscribe(() => {
        if (active) {
          setChanged(true);
        }
      }, check)
      .then((stop) => {
        if (active) void check();
        return stop;
      })
      .catch(() => {
        if (active) {
          setNotificationError(true);
          void check();
        }
      });
    void subscription.then(() => {
      if (active) setListening(true);
    });
    return () => {
      active = false;
      clearInterval(timer);
      void subscription.then((stop) => stop?.());
    };
  }, [api]);

  // Subscribe before reading, so a commit during the first query cannot be missed.
  useEffect(() => {
    if (!listening) return;
    let active = true;
    setBusy(true);
    setError("");
    const range = { from: filter.from, to: filter.to };
    Promise.all([api.list(filter), api.summary(range), api.gaps(range)])
      .then(([page, summary, gaps]) => {
        if (active) {
          setData({ page, summary, gaps });
          list.current?.scrollTo?.(0, 0);
        }
      })
      .catch(() => {
        if (active) {
          setData(undefined);
          setError("Unable to read local history. Check storage and retry.");
        }
      })
      .finally(() => {
        if (active) setBusy(false);
      });
    return () => {
      active = false;
    };
  }, [api, filter, listening]);

  // A commit can race the first read. Only replace an empty view automatically.
  useEffect(() => {
    if (changed && !busy && !filter.cursor && !data?.summary.hasHistory) {
      setChanged(false);
      setFilter((f) => ({ ...f }));
    }
  }, [busy, changed, filter, data]);

  function navigate(next: Filter, stack: (Cursor | undefined)[] = []) {
    selection.current++;
    setSelected(undefined);
    setDetailError(false);
    setFilter(next);
    setHistory(stack);
    if (!next.cursor) setChanged(false);
  }
  function apply(next: Form) {
    setForm(next);
    try {
      navigate(query(next));
      setInvalid(false);
    } catch {
      setInvalid(true);
    }
  }
  async function select(id: string) {
    const request = ++selection.current;
    setDetailError(false);
    setSelected(undefined);
    try {
      const event = await api.detail(id);
      if (request === selection.current) setSelected(event);
    } catch {
      if (request === selection.current) setDetailError(true);
    }
  }
  const summary = data?.summary;
  const page = data?.page;
  const last = status?.sources
    .flatMap((s) => (s.lastSuccessAt ? [s.lastSuccessAt] : []))
    .sort()
    .at(-1);
  return (
    <main>
      {demo && (
        <strong className="demo">Demo / sample events — not your PC</strong>
      )}
      <header>
        <h1>What Happened?</h1>
        <div role="status">
          <strong>
            {demo
              ? "Preview"
              : "Windows · " + (status?.state ?? "status unknown")}
          </strong>
          {status?.storageError && " · Storage unavailable"}
          {last && <small>Last success {stamp(last)}</small>}
        </div>
        {!demo && api.toggleRecording && (
          <button
            disabled={!status || status.storageError || status.state === "starting"}
            onClick={() => {
              setRecordingError(false);
              void api.toggleRecording?.().catch(() => setRecordingError(true));
            }}
          >
            {status?.state === "paused" ? "Resume recording" : "Pause recording"}
          </button>
        )}
        <button onClick={() => navigate({ ...filter, cursor: undefined })}>
          {changed ? "Updates available · Refresh" : "Refresh"}
        </button>
        {!demo && api.quit && (
          <button onClick={() => void api.quit?.().catch(() => setQuitError(true))}>
            Quit
          </button>
        )}
      </header>
      {statusError && (
        <p role="alert">Cannot read recorder status. Retrying…</p>
      )}
      {notificationError && (
        <p role="alert">
          Live notifications unavailable. Refresh to check for changes.
        </p>
      )}
      {recordingError && <p role="alert">Could not change the recording state.</p>}
      {quitError && <p role="alert">Could not quit the application.</p>}
      <Coverage
        status={status}
        gaps={data?.gaps ?? []}
        hasGaps={!!summary?.hasGaps}
      />
      <form
        onSubmit={(e) => {
          e.preventDefault();
          apply(form);
        }}
      >
        {(["from", "to"] as const).map((k) => (
          <label key={k}>
            {k === "from" ? "From (local)" : "Until (exclusive)"}
            <input
              required
              type="datetime-local"
              value={form[k]}
              onChange={(e) => setForm({ ...form, [k]: e.target.value })}
            />
          </label>
        ))}
        {(["category", "severity"] as const).map((k) => (
          <label key={k}>
            {k === "category" ? "Category" : "Severity"}
            <select
              value={form[k]}
              onChange={(e) => setForm({ ...form, [k]: e.target.value })}
            >
              <option value="">All</option>
              {(k === "category" ? categories : severities).map((v) => (
                <option key={v}>{v}</option>
              ))}
            </select>
          </label>
        ))}
        <label className="search">
          Search
          <input
            type="search"
            maxLength={200}
            placeholder="Provider, title or event ID"
            value={form.search}
            onChange={(e) => setForm({ ...form, search: e.target.value })}
          />
        </label>
        <button className="primary">Apply</button>
        <button type="button" onClick={() => apply(today())}>
          Clear · Today
        </button>
      </form>
      {invalid && (
        <p role="alert">
          Choose valid local times with the start before the end.
        </p>
      )}
      {error && (
        <p role="alert">
          {error} <button onClick={() => navigate({ ...filter })}>Retry</button>
        </p>
      )}
      {busy && <span role="status">Loading history…</span>}
      {summary && (
        <section className="counts">
          <span>
            All in range · {stamp(filter.from)} – {stamp(filter.to)}
          </span>
          <b>{summary.count} events</b>
          <span>{summary.warnings} warnings</span>
          <span>{summary.errors} errors</span>
          <span>{summary.critical} critical</span>
        </section>
      )}
      <section className="workspace" aria-busy={busy}>
        <section className="timeline">
          <div className="bar">
            <h2>Timeline</h2>
            <button
              disabled={busy || !history.length}
              onClick={() =>
                navigate(
                  { ...filter, cursor: history.at(-1) },
                  history.slice(0, -1),
                )
              }
            >
              Newer
            </button>
            <span>Page {history.length + 1}</span>
            <button
              disabled={busy || !page?.nextCursor}
              onClick={() =>
                navigate({ ...filter, cursor: page?.nextCursor ?? undefined }, [
                  ...history,
                  filter.cursor,
                ])
              }
            >
              Older
            </button>
          </div>
          <div className="rows" ref={list}>
            {!busy && page && !page.items.length && (
              <p>
                {summary?.hasHistory
                  ? "No events match these filters."
                  : "No stored events yet."}{" "}
                {status?.state !== "recording" &&
                  !demo &&
                  "Check source coverage."}
              </p>
            )}
            {page?.items.map((e, i) => (
              <Fragment key={e.id}>
                {(!i || day(page.items[i - 1]) !== day(e)) && <h3>{day(e)}</h3>}
                <button
                  className="row"
                  aria-pressed={selected?.id === e.id}
                  disabled={busy}
                  onClick={() => void select(e.id)}
                >
                  <time dateTime={e.occurredAt}>{clock(e)}</time>
                  <span className={e.severity}>{e.severity}</span>
                  <span>
                    {e.title}
                    <small>
                      {e.category}{e.source === "windows_event_log" ? ` · Record ${e.sourceRecordId}` : ` · ${e.provider}`}
                    </small>
                  </span>
                </button>
              </Fragment>
            ))}
          </div>
        </section>
        {selected ? (
          <Evidence
            event={selected}
            nearby={() => {
              const t = Date.parse(selected.occurredAt);
              apply({
                ...today(),
                from: local(new Date(t - 300000)),
                to: local(new Date(t + 360000)),
              });
            }}
          />
        ) : (
          <aside>
            <h2>Event details</h2>
            {detailError ? (
              <p role="alert">Could not load this record. Refresh history.</p>
            ) : (
              <p>Select an event to inspect its source and timestamps.</p>
            )}
          </aside>
        )}
      </section>
    </main>
  );
}
