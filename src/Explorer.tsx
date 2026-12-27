import { memo, useState } from "react";
import {
  severities,
  type Cell,
  type Entry,
  type Range,
  type Severity,
} from "./ipc";
import type { Locale } from "./locale";

const paths = {
  all: "M3 5h18M3 12h18M3 19h18M6 4v2M16 11v2M10 18v2",
  system: "M3 4h18v13H3zM12 17v4m-4 0h8",
  applications: "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z",
  devices:
    "M12 21V3m-3 3 3-3 3 3M12 17l-6-5V9m6 5 6-5V7M5 9h2v2H5zM17 5h2v2h-2zM10 20a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
  audio: "M3 10v4m5-9v14m4-16v18m4-15v12m5-9v6",
  settings:
    "M10 3l1-1h2l1 1 .6 2 2 .9 2-.6 2 3-1.4 2v3.4l1.4 2-2 3-2-.6-2 .9-.6 2-1 1h-2l-1-1-.6-2-2-.9-2 .6-2-3 1.4-2v-3.4l-1.4-2 2-3 2 .6 2-.9zM8.5 12a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0-7 0",
  coverage: "M2 12h5l3-8 4 16 3-8h5",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6",
  date: "M3 5h18v16H3zM8 3v4m8-4v4M3 10h18",
  refresh: "M20 10a8 8 0 1 0-1 7M20 4v6h-6",
  close: "M6 6l12 12M6 18 18 6",
  clear: "M4 5h16l-7 8v7l-3-2v-5zM17 15l5 5m-5 0 5-5",
  pause: "M8 5v14m8-14v14",
  resume: "M6 4v16l13-8z",
  left: "M15 6l-6 6 6 6",
  right: "M9 6l6 6-6 6",
  down: "M6 9l6 6 6-6",
  enter: "M20 5v10H5m5-5-5 5 5 5",
  levels: "M4 18h16M7 12h10M10 6h4",
  logo: "M1 13h4l3-9 4 16 4-12 2 5h5",
};
export function Icon({ name }: { name: keyof typeof paths }) {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.65"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={paths[name]} />
    </svg>
  );
}

export const Histogram = memo(function Histogram({
  cells,
  range,
  l,
  selected,
}: {
  cells: Cell[];
  range: Range;
  l: Locale;
  selected?: string;
}) {
  const start = Date.parse(range.from),
    span = Date.parse(range.to) - start;
  const bins = Array.from({ length: 96 }, () => ({
    total: 0,
    levels: {} as Partial<Record<Severity, number>>,
  }));
  for (const [i, s, n] of cells) {
    bins[i].total += n;
    bins[i].levels[s] = n;
  }
  const peak = Math.max(1, ...bins.map((b) => b.total));
  const current = selected
    ? Math.floor(((Date.parse(selected) - start) * 96) / span)
    : -1;
  const tick = new Intl.DateTimeFormat(l.lang, {
    hourCycle: "h23",
    hour: "2-digit",
    minute: "2-digit",
    ...(span > 86400000 ? { month: "short", day: "numeric" } : {}),
    ...(span < 5760000 ? { second: "2-digit" } : {}),
  });
  const at = (i: number) => tick.format(start + (span * i) / 96);
  return (
    <figure aria-label={l.t("distribution")}>
      {[1, 0.5, 0].map((r) =>
        (peak * r) % 1 ? null : (
          <div key={r} className="gridline" style={{ bottom: r * 100 + "%" }}>
            <span>{peak * r}</span>
          </div>
        ),
      )}
      <div className="bins">
        {bins.map(({ total, levels }, i) => (
          <div
            key={i}
            className={i === current ? "bin active" : "bin"}
            title={
              at(i) +
              " – " +
              at(i + 1) +
              " · " +
              total +
              Object.entries(levels)
                .map(([s, n]) => "\n" + l.value(s) + " · " + n)
                .join("")
            }
          >
            {severities.map((s) =>
              levels[s] ? (
                <i
                  key={s}
                  className={s}
                  style={{ height: (100 * levels[s]!) / peak + "%" }}
                />
              ) : null,
            )}
          </div>
        ))}
      </div>
      <div className="ticks">
        {[0, 24, 48, 72, 96].map((i) => (
          <span key={i}>{at(i)}</span>
        ))}
      </div>
    </figure>
  );
});

export function Inspector({
  e,
  l,
  nearby,
  close,
}: {
  e: Entry;
  l: Locale;
  nearby: () => void;
  close: () => void;
}) {
  const [width, setWidth] = useState(344);
  const resize = (n: number) =>
    setWidth(Math.round(Math.min(Math.max(280, n), window.innerWidth * 0.6)));
  const { t, value } = l,
    m = e.metadata,
    win = e.source === "windows_event_log";
  return (
    <aside aria-label={t("details")} style={{ width }}>
      <div
        className="handle"
        role="separator"
        tabIndex={0}
        aria-orientation="vertical"
        aria-label={t("resize")}
        aria-valuenow={width}
        aria-valuemin={280}
        aria-valuemax={Math.round(window.innerWidth * 0.6)}
        onKeyDown={(ev) => {
          if (ev.key === "ArrowLeft") resize(width + 16);
          if (ev.key === "ArrowRight") resize(width - 16);
        }}
        onPointerDown={(ev) => ev.currentTarget.setPointerCapture(ev.pointerId)}
        onPointerMove={(ev) => {
          if (ev.currentTarget.hasPointerCapture(ev.pointerId))
            resize(window.innerWidth - ev.clientX);
        }}
      />
      <header>
        <h2>{t("details")}</h2>
        <button aria-label={t("close")} onClick={close}>
          <Icon name="close" />
        </button>
      </header>
      <div className="content">
        <div className="meta">
          <span className={"level " + e.severity}>{t(e.severity)}</span> ·{" "}
          {t(e.category)}
        </div>
        <h3>{l.title(e)}</h3>
        <dl>
          {Object.entries({
            [t("localTime")]: l.stamp(e.occurredAt),
            [t("sourceTime")]: e.occurredAt,
            [t("ingested")]: e.ingestedAt,
            [t("source")]: win ? t("log") : e.provider,
            ...(win
              ? {
                  [t("channel")]: e.channel,
                  [t("provider")]: e.provider,
                  [t("eventId")]: e.sourceEventId,
                  [t("recordId")]: e.sourceRecordId,
                  [t("level")]: m.level,
                  [t("pid")]: m.publisherPid,
                  [t("activity")]: m.activityId,
                }
              : {
                  [t("deviceId")]: e.sourceRecordId || t("none"),
                  [t("deviceName")]: m.deviceName,
                  ...(m.deviceClass
                    ? { [t("deviceClass")]: m.deviceClass }
                    : {}),
                  ...(m.direction
                    ? {
                        [t("direction")]: value(m.direction),
                        [t("role")]: value(m.role),
                        [t("previous")]: m.previousKnown
                          ? (m.previousName ?? m.previousId ?? t("none"))
                          : t("unknown"),
                        [t("current")]:
                          m.deviceName ?? m.currentId ?? t("none"),
                      }
                    : {}),
                  ...(m.endpointState
                    ? { [t("state")]: value(m.endpointState) }
                    : {}),
                }),
          }).map(([k, v]) => (
            <div key={k}>
              <dt>{k}</dt>
              <dd>{v ?? t("unknown")}</dd>
            </div>
          ))}
        </dl>
        {win && <p>{t("pidNote")}</p>}
        <button className="control" onClick={nearby}>
          <Icon name="date" />
          {t("nearby")}
        </button>
        <p>{t("note")}</p>
      </div>
    </aside>
  );
}
