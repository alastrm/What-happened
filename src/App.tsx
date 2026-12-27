import {
  Fragment,
  memo,
  useCallback,
  useMemo,
  useEffect,
  useRef,
  useState,
} from "react";
import {
  type Cell,
  type Language,
  type Range,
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

import { locale, systemLanguage } from "./locale";
import { Icon, Inspector, Histogram } from "./Explorer";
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

export function App({ api, demo = false }: { api: Api; demo?: boolean }) {
  const [form, setForm] = useState(() => today());
  const [recordingError, setRecordingError] = useState(false);
  const [quitError, setQuitError] = useState(false);
  const [filter, setFilter] = useState(() => query(form));
  const [history, setHistory] = useState<(Cursor | undefined)[]>([]);
  const [data, setData] = useState<{
    cells: Cell[];
    range: Range;
    page: Page;
    summary: Summary;
    gaps: Gap[];
  }>();
  const [status, setStatus] = useState<Status>();
  const [error, setError] = useState(false);
  const [invalid, setInvalid] = useState(false);
  const [statusError, setStatusError] = useState(false);
  const [notificationError, setNotificationError] = useState(false);
  const [listening, setListening] = useState(false);
  const [changed, setChanged] = useState(false);
  const [busy, setBusy] = useState(true);
  const [selected, setSelected] = useState<Entry>();
  const [detailError, setDetailError] = useState(false);
  const chart = useRef<{ key: string; cells: Cell[] } | undefined>(undefined);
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
    setError(false);
    const range = { from: filter.from, to: filter.to };
    const key = JSON.stringify({ ...filter, cursor: undefined });
    const histogram =
      chart.current?.key === key ? chart.current.cells : api.histogram(filter);
    Promise.all([
      api.list(filter),
      api.summary(range),
      api.gaps(range),
      histogram,
    ])
      .then(([page, summary, gaps, cells]) => {
        if (active) {
          chart.current = { key, cells };
          setData({ page, summary, gaps, cells, range });
          list.current?.scrollTo?.(0, 0);
        }
      })
      .catch(() => {
        if (active) {
          setData(undefined);
          setError(true);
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
    if (
      changed &&
      !busy &&
      !filter.cursor &&
      data &&
      !data.summary.hasHistory
    ) {
      setChanged(false);
      chart.current = undefined;
      setFilter((f) => ({ ...f }));
    }
  }, [busy, changed, filter, data]);

  function navigate(next: Filter, stack: (Cursor | undefined)[] = []) {
    selection.current++;
    setSelected(undefined);
    setDetailError(false);
    if (!next.cursor) chart.current = undefined;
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
  const select = useCallback(
    async (id: string) => {
      const request = ++selection.current;
      setDetailError(false);
      try {
        const event = await api.detail(id);
        if (request === selection.current) setSelected(event);
      } catch {
        if (request === selection.current) {
          setSelected(undefined);
          setDetailError(true);
        }
      }
    },
    [api],
  );
  const summary = data?.summary;
  const page = data?.page;
  const last = status?.sources
    .flatMap((s) => (s.lastSuccessAt ? [s.lastSuccessAt] : []))
    .sort()
    .at(-1);
  const [dialog, setDialog] = useState<"settings" | "coverage" | "range">();
  const modal = useRef<HTMLDialogElement>(null);
  const [bounds, setBounds] = useState({ from: form.from, to: form.to });
  const [lang, setLang] = useState<Language>(systemLanguage);
  const [languageError, setLanguageError] = useState(false);
  const [saving, setSaving] = useState(false);
  const l = useMemo(() => locale(lang), [lang]);
  const { t } = l;
  useEffect(() => {
    let active = true;
    api
      .language?.()
      .then((v) => {
        if (active) setLang(v);
      })
      .catch(() => {
        if (active) setLanguageError(true);
      });
    return () => {
      active = false;
    };
  }, [api]);
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);
  useEffect(() => {
    if (dialog) modal.current?.showModal();
    else if (modal.current?.open) modal.current.close();
  }, [dialog]);
  function close() {
    selection.current++;
    setSelected(undefined);
    setDetailError(false);
  }
  const dateLabel =
    form.from === today().from && form.to === today().to
      ? t("today")
      : l.day(form.from) === l.day(form.to)
        ? l.day(form.from) +
          " · " +
          form.from.slice(11) +
          " – " +
          form.to.slice(11)
        : l.day(form.from) + " – " + l.day(form.to);
  const paused = status?.state === "paused";
  const toggle = paused ? "resume" : "pause";
  const state = demo ? "preview" : (status?.state ?? "unknown");
  return (
    <main
      onKeyDown={(ev) => {
        if (ev.key === "Escape" && !dialog) close();
      }}
    >
      {demo && <div className="demo">{t("demo")}</div>}
      <div className="shell">
        <nav>
          <h1>
            <Icon name="logo" />
            <span>What Happened?</span>
          </h1>
          <div className="caption">{t("categories")}</div>
          {(["all", ...categories] as const).map((k) => (
            <button
              key={k}
              aria-label={t(k)}
              title={t(k)}
              aria-pressed={(filter.category ?? "all") === k}
              onClick={() => apply({ ...form, category: k === "all" ? "" : k })}
            >
              <Icon name={k} />
              <span>{t(k)}</span>
            </button>
          ))}
          <div className="bottom">
            <button
              title={t("coverage")}
              aria-label={t("coverage")}
              onClick={() => setDialog("coverage")}
            >
              <Icon name="coverage" />
              <span>{t("coverage")}</span>
              {summary?.hasGaps && <small title={t("gaps")}>{t("gaps")}</small>}
            </button>
            <button
              title={t("settings")}
              aria-label={t("settings")}
              onClick={() => setDialog("settings")}
            >
              <Icon name="settings" />
              <span>{t("settings")}</span>
            </button>
            <div className="recorder">
              <button
                className={"level " + state}
                aria-label={t(state)}
                title={t(state)}
                onClick={() => setDialog("coverage")}
              >
                <span role="status">{t(state)}</span>
              </button>
              {!demo && api.toggleRecording && (
                <button
                  disabled={
                    !status || status.storageError || state === "starting"
                  }
                  title={t(toggle)}
                  aria-label={t(toggle)}
                  onClick={() => {
                    setRecordingError(false);
                    void api
                      .toggleRecording?.()
                      .catch(() => setRecordingError(true));
                  }}
                >
                  <Icon name={toggle} />
                </button>
              )}
            </div>
          </div>
        </nav>
        <section className="work">
          <form
            onSubmit={(ev) => {
              ev.preventDefault();
              apply(form);
            }}
          >
            <div className="control search">
              <Icon name="search" />
              <input
                type="search"
                aria-label={t("search")}
                maxLength={200}
                placeholder={t("placeholder")}
                value={form.search}
                onChange={(ev) => setForm({ ...form, search: ev.target.value })}
              />
              <button aria-label={t("apply")} title={t("apply")}>
                <Icon name="enter" />
              </button>
            </div>
            <button
              type="button"
              className="control date"
              title={l.stamp(filter.from) + " – " + l.stamp(filter.to)}
              onClick={() => {
                setBounds({ from: form.from, to: form.to });
                setInvalid(false);
                setDialog("range");
              }}
            >
              <Icon name="date" />
              <span>{dateLabel}</span>
              <Icon name="down" />
            </button>
            <label className="control">
              <Icon name="levels" />
              <select
                aria-label={t("severity")}
                value={form.severity}
                onChange={(ev) => apply({ ...form, severity: ev.target.value })}
              >
                <option value="">{t("levels")}</option>
                {severities.map((s) => (
                  <option key={s} value={s}>
                    {t(s)}
                  </option>
                ))}
              </select>
            </label>
            <button
              type="button"
              title={t("clear")}
              aria-label={t("clear")}
              onClick={() => apply(today())}
            >
              <Icon name="clear" />
            </button>
            <button
              type="button"
              title={t("refresh")}
              aria-label={t("refresh")}
              onClick={() => navigate({ ...filter, cursor: undefined })}
            >
              <Icon name="refresh" />
            </button>
          </form>
          {changed && (
            <button
              className="updates"
              onClick={() => navigate({ ...filter, cursor: undefined })}
            >
              {t("updates")} · {t("refresh")}
            </button>
          )}
          {[
            statusError && "statusError",
            notificationError && "notificationError",
            recordingError && "recordingError",
            quitError && "quitError",
            status?.storageError && "storage",
            detailError && "detailError",
            languageError && !dialog && "saveError",
          ].map(
            (k) =>
              k && (
                <p role="alert" key={k}>
                  {l.value(k)}
                </p>
              ),
          )}
          {error && (
            <p role="alert">
              {t("readError")}{" "}
              <button onClick={() => navigate({ ...filter })}>
                {t("retry")}
              </button>
            </p>
          )}
          <div className="workspace" aria-busy={busy}>
            <section className="timeline">
              {data && (
                <Histogram
                  cells={data.cells}
                  range={data.range}
                  l={l}
                  selected={selected?.occurredAt}
                />
              )}
              <div className="rows" ref={list}>
                <div className="columns">
                  <span>{t("time")}</span>
                  <span>{t("category")}</span>
                  <span>{t("severity")}</span>
                  <span>{t("message")}</span>
                </div>
                {busy && <p role="status">{t("loading")}</p>}
                {!busy && page && !page.items.length && (
                  <p>
                    {summary?.hasHistory ? t("noMatch") : t("empty")}{" "}
                    {status?.state !== "recording" && !demo && t("check")}
                  </p>
                )}
                <Rows
                  page={page}
                  l={l}
                  busy={busy}
                  selectedId={selected?.id}
                  select={select}
                />
              </div>
            </section>
            {selected && (
              <Inspector
                e={selected}
                l={l}
                close={close}
                nearby={() => {
                  const ms = Date.parse(selected.occurredAt);
                  apply({
                    ...today(),
                    from: local(new Date(ms - 300000)),
                    to: local(new Date(ms + 360000)),
                  });
                }}
              />
            )}
          </div>
          <footer>
            {summary && (
              <div className="counts">
                <span>
                  {t("total")} <b>{summary.count.toLocaleString(lang)}</b>
                </span>
                <span className="level warning">
                  {t("warnings")} {summary.warnings.toLocaleString(lang)}
                </span>
                <span className="level error">
                  {t("errors")} {summary.errors.toLocaleString(lang)}
                </span>
                <span className="level critical">
                  {t("criticals")} {summary.critical.toLocaleString(lang)}
                </span>
              </div>
            )}
            <button
              disabled={busy || !history.length}
              title={t("newer")}
              aria-label={t("newer")}
              onClick={() =>
                navigate(
                  { ...filter, cursor: history.at(-1) },
                  history.slice(0, -1),
                )
              }
            >
              <Icon name="left" />
            </button>
            {t("page")} {history.length + 1}
            <button
              disabled={busy || !page?.nextCursor}
              title={t("older")}
              aria-label={t("older")}
              onClick={() =>
                navigate({ ...filter, cursor: page?.nextCursor ?? undefined }, [
                  ...history,
                  filter.cursor,
                ])
              }
            >
              <Icon name="right" />
            </button>
          </footer>
        </section>
      </div>
      <dialog
        ref={modal}
        aria-labelledby="modal-title"
        onCancel={() => setDialog(undefined)}
      >
        {dialog && (
          <>
            <header>
              <h2 id="modal-title">{t(dialog)}</h2>
              <button
                aria-label={t("close")}
                onClick={() => setDialog(undefined)}
              >
                <Icon name="close" />
              </button>
            </header>
            <div className="content">
              {dialog === "settings" ? (
                <>
                  <label>
                    {t("language")}
                    <select
                      value={lang}
                      disabled={saving}
                      onChange={async (ev) => {
                        const v = ev.target.value as Language;
                        setSaving(true);
                        setLanguageError(false);
                        try {
                          await api.setLanguage?.(v);
                          setLang(v);
                        } catch {
                          setLanguageError(true);
                        } finally {
                          setSaving(false);
                        }
                      }}
                    >
                      <option value="en">English</option>
                      <option value="ru">Русский</option>
                    </select>
                  </label>
                  {languageError && <p role="alert">{t("saveError")}</p>}
                  {!demo && api.quit && (
                    <button
                      className="control"
                      onClick={() => {
                        setDialog(undefined);
                        void api.quit?.().catch(() => setQuitError(true));
                      }}
                    >
                      {t("quit")}
                    </button>
                  )}
                </>
              ) : dialog === "range" ? (
                <>
                  {(["from", "to"] as const).map((k) => (
                    <label key={k}>
                      {t(k)}
                      <input
                        type="datetime-local"
                        value={bounds[k]}
                        onChange={(ev) =>
                          setBounds({ ...bounds, [k]: ev.target.value })
                        }
                      />
                    </label>
                  ))}
                  {invalid && <p role="alert">{t("invalid")}</p>}
                  <button
                    className="control"
                    onClick={() => {
                      setDialog(undefined);
                      apply({ ...form, from: today().from, to: today().to });
                    }}
                  >
                    {t("today")}
                  </button>
                  <button
                    className="control"
                    onClick={() => {
                      try {
                        query({ ...form, ...bounds });
                        apply({ ...form, ...bounds });
                        setDialog(undefined);
                      } catch {
                        setInvalid(true);
                      }
                    }}
                  >
                    {t("apply")}
                  </button>
                </>
              ) : (
                <>
                  <p>{t("scope")}</p>
                  <p>{t("limits")}</p>
                  {last && (
                    <p>
                      {t("last")} · {l.stamp(last)}
                    </p>
                  )}
                  {status?.sources.map((s) => (
                    <section key={s.sourceKey}>
                      <b>
                        {s.sourceKey} · {t(s.state)}
                      </b>{" "}
                      {s.lastErrorCode && l.reason(s.lastErrorCode)}
                      <p>
                        {t("last")} ·{" "}
                        {s.lastSuccessAt
                          ? l.stamp(s.lastSuccessAt)
                          : t("unknown")}
                      </p>
                    </section>
                  ))}
                  <p>{t("gapNote")}</p>
                  {data?.gaps.length ? (
                    data.gaps.map((g, i) => (
                      <p key={i}>
                        {g.sourceKey} · {l.reason(g.reasonCode)}
                        <br />
                        {g.startedAt && l.stamp(g.startedAt) + " – "}
                        {l.stamp(g.detectedAt)}
                      </p>
                    ))
                  ) : (
                    <p>{t(summary?.hasGaps ? "outside" : "noGaps")}</p>
                  )}
                </>
              )}
            </div>
          </>
        )}
      </dialog>
    </main>
  );
}

const Rows = memo(function Rows({
  page,
  l,
  busy,
  selectedId,
  select,
}: {
  page?: Page;
  l: ReturnType<typeof locale>;
  busy: boolean;
  selectedId?: string;
  select: (id: string) => Promise<void>;
}) {
  const { t } = l;
  const titles = useMemo(() => page?.items.map(l.title) ?? [], [page, l]);
  return (
    <>
      {page?.items.map((e, i) => (
        <Fragment key={e.id}>
          {(!i ||
            l.day(page.items[i - 1].occurredAt) !== l.day(e.occurredAt)) && (
            <div className="day">{l.day(e.occurredAt)}</div>
          )}
          <button
            className="row"
            title={titles[i]}
            aria-pressed={selectedId === e.id}
            disabled={busy}
            onClick={() => void select(e.id)}
          >
            <time dateTime={e.occurredAt}>{l.time(e.occurredAt)}</time>
            <span>
              <Icon name={e.category} />
              {t(e.category)}
            </span>
            <span className={"level " + e.severity}>{t(e.severity)}</span>
            <span>{titles[i]}</span>
          </button>
        </Fragment>
      ))}
    </>
  );
});
