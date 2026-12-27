import type { Entry, Language } from "./ipc";
export const labels = {
  demo: [
    "Demo / sample events — not your PC",
    "Демо / примеры событий, а не данные вашего ПК",
  ],
  preview: ["Preview", "Демо"],
  categories: ["Categories", "Категории"],
  all: ["All events", "Все события"],
  system: ["System", "Система"],
  applications: ["Applications", "Приложения"],
  devices: ["Devices", "Устройства"],
  audio: ["Audio", "Звук"],
  settings: ["Settings", "Настройки"],
  language: ["Language", "Язык"],
  saveError: ["Could not update language settings", "Не удалось изменить язык"],
  quit: ["Quit", "Выйти"],
  pause: ["Pause recording", "Приостановить запись"],
  resume: ["Resume recording", "Продолжить запись"],
  recording: ["Recording", "Идёт запись"],
  starting: ["Starting", "Запуск"],
  degraded: ["Partial coverage", "Часть источников недоступна"],
  unavailable: ["Unavailable", "Недоступно"],
  paused: ["Paused", "На паузе"],
  stopped: ["Stopped", "Остановлено"],
  unknown: ["Unknown", "Неизвестно"],
  last: [
    "Last successful connection or write",
    "Последнее подключение или запись",
  ],
  storage: ["Storage unavailable", "Хранилище недоступно"],
  statusError: [
    "Cannot read recorder status. Retrying…",
    "Не удалось получить состояние записи. Повторяем попытку…",
  ],
  notificationError: [
    "Notifications unavailable. Refresh to check for changes.",
    "Уведомления недоступны. Обновите журнал вручную.",
  ],
  recordingError: [
    "Could not change the recording state",
    "Не удалось изменить состояние записи",
  ],
  quitError: [
    "Could not quit the application",
    "Не удалось закрыть приложение",
  ],
  coverage: ["Source coverage", "Источники"],
  scope: [
    "Selected System and Application events, USB and Core Audio changes. Closing the window keeps recording in the tray.",
    "Записываются отдельные события System и Application, изменения USB и Core Audio. После закрытия окна запись продолжается в трее.",
  ],
  limits: [
    "Initial import covers up to 24 hours and 2,500 events per channel. Retention is limited to 30 days or 100,000 events.",
    "При первом запуске загружается до 2 500 событий на канал за последние сутки. Журнал хранит до 100 000 событий за 30 дней.",
  ],
  gaps: ["Gaps recorded", "Есть пропуски"],
  gapNote: [
    "Up to 50 gaps overlapping this range. Some boundaries are unknown.",
    "До 50 пропусков за выбранный период. Границы некоторых пропусков неизвестны.",
  ],
  outside: [
    "Gaps were detected outside this range",
    "Пропуски за пределами периода",
  ],
  noGaps: [
    "No reported gaps in this range",
    "В этом периоде пропусков не обнаружено",
  ],
  intentional_pause: [
    "Recording paused by user",
    "Пауза по запросу пользователя",
  ],
  resume_boundary_unavailable: [
    "Resume position unavailable",
    "Не удалось определить позицию возобновления",
  ],
  notification_queue_overflow: [
    "Notification queue full",
    "Очередь уведомлений переполнена",
  ],
  invalid_or_oversize_record: [
    "Invalid or oversized event",
    "Запись повреждена или слишком велика",
  ],
  initial_limit: [
    "Initial import limit reached",
    "Достигнут лимит начальной загрузки",
  ],
  stale_or_changed_bookmark: [
    "Log position changed or expired",
    "Позиция в журнале изменилась или устарела",
  ],
  stale_bookmark: ["Log position expired", "Позиция в журнале устарела"],
  access_denied: ["Access denied", "Доступ запрещён"],
  invalid_record: ["Invalid record", "Некорректная запись"],
  sourceError: ["Source error", "Ошибка источника"],
  refresh: ["Refresh", "Обновить"],
  updates: ["Updates available", "Есть обновления"],
  loading: ["Loading history…", "Загрузка журнала…"],
  readError: [
    "Unable to read local history. Check storage and retry.",
    "Не удалось прочитать журнал. Проверьте хранилище и повторите попытку.",
  ],
  retry: ["Retry", "Повторить"],
  empty: ["No stored events yet", "В журнале пока нет событий"],
  noMatch: ["No events match these filters", "По этим фильтрам событий нет"],
  check: ["Check source coverage", "Проверьте состояние источников"],
  search: ["Search", "Поиск"],
  placeholder: [
    "Search by provider, title or event ID",
    "Поиск по поставщику, названию или ID",
  ],
  apply: ["Apply", "Применить"],
  clear: ["Clear · Today", "Сбросить · Сегодня"],
  today: ["Today", "Сегодня"],
  range: ["Date range", "Период"],
  from: ["From (local)", "Начало (местное время)"],
  to: ["Until (exclusive)", "Конец (не включая)"],
  invalid: [
    "Choose valid local times with the start before the end",
    "Укажите корректное местное время начала и конца периода",
  ],
  severity: ["Severity", "Уровень"],
  levels: ["All levels", "Все уровни"],
  info: ["Info", "Сведения"],
  warning: ["Warning", "Предупреждение"],
  error: ["Error", "Ошибка"],
  critical: ["Critical", "Критическое"],
  timeline: ["Timeline", "Журнал событий"],
  time: ["Time", "Время"],
  category: ["Category", "Категория"],
  message: ["Event", "Событие"],
  events: ["Events", "События"],
  distribution: ["Event distribution", "Распределение событий"],
  total: ["All in range", "Всего за период"],
  warnings: ["Warnings", "Предупреждения"],
  errors: ["Errors", "Ошибки"],
  criticals: ["Critical", "Критические"],
  newer: ["Newer", "Новее"],
  older: ["Older", "Старее"],
  page: ["Page", "Страница"],
  close: ["Close", "Закрыть"],
  details: ["Event details", "Детали события"],
  resize: ["Resize inspector", "Ширина панели"],
  detailError: [
    "Could not load this record. Refresh history.",
    "Не удалось загрузить запись. Обновите журнал.",
  ],
  localTime: ["Local time", "Местное время"],
  sourceTime: ["Source time (UTC)", "Время события (UTC)"],
  ingested: ["Ingested (UTC)", "Записано (UTC)"],
  source: ["Source", "Источник"],
  log: ["Windows Event Log", "Журнал событий Windows"],
  channel: ["Channel", "Канал"],
  provider: ["Provider", "Поставщик"],
  eventId: ["Event ID", "ID события"],
  recordId: ["Record ID", "ID записи"],
  level: ["Source level", "Уровень источника"],
  pid: ["Publisher PID", "PID поставщика"],
  activity: ["Activity ID", "ID операции"],
  deviceId: ["Device or endpoint ID", "ID устройства"],
  deviceName: ["Device name", "Устройство"],
  deviceClass: ["Device class", "Класс устройства"],
  direction: ["Direction", "Направление"],
  role: ["Role", "Роль"],
  previous: ["Previous endpoint", "Предыдущее устройство"],
  current: ["Current endpoint", "Текущее устройство"],
  none: ["None", "Нет"],
  state: ["State", "Состояние"],
  pidNote: [
    "The PID identifies the publisher. The affected process is unknown.",
    "PID относится к поставщику события. Затронутый процесс неизвестен.",
  ],
  nearby: ["Show nearby events", "События рядом"],
  note: [
    "About five minutes either side, across all sources. Timing alone does not establish a cause.",
    "Примерно пять минут до и после события по всем источникам. Совпадение по времени не доказывает связь.",
  ],
  input: ["Input", "Ввод"],
  output: ["Output", "Вывод"],
  console: ["Console", "Консоль"],
  multimedia: ["Multimedia", "Мультимедиа"],
  communications: ["Communications", "Связь"],
  added: ["Added", "Добавлено"],
  removed: ["Removed", "Удалено"],
  available: ["Available", "Доступно"],
  disabled: ["Disabled", "Отключено"],
  "not present": ["Not present", "Отсутствует"],
  unplugged: ["Unplugged", "Отсоединено"],
  "state unknown": ["Unknown state", "Состояние неизвестно"],
  audioDevice: ["Audio endpoint", "Аудиоустройство"],
  "usb.connected": ["USB device connected", "USB-устройство подключено"],
  "usb.disconnected": ["USB device disconnected", "USB-устройство отключено"],
  outputChange: ["Default output changed", "Смена основного устройства вывода"],
  inputChange: ["Default input changed", "Смена основного устройства ввода"],
  "Operating system started": [
    "Operating system started",
    "Запуск операционной системы",
  ],
  "Operating system shutting down": [
    "Operating system shutting down",
    "Завершение работы системы",
  ],
  "Event log service started": [
    "Event log service started",
    "Запуск службы журнала событий",
  ],
  "Event log service stopped": [
    "Event log service stopped",
    "Остановка службы журнала событий",
  ],
  "Windows event": ["Windows event", "Событие Windows"],
  "Sample event": ["Sample event", "Пример события"],
  browser: [
    "Open the Windows app for local events. For samples, run npm run fixture.",
    "Откройте приложение Windows для просмотра журнала. Для примеров выполните npm run fixture.",
  ],
};
export type Key = keyof typeof labels;
export const systemLanguage = (): Language =>
  navigator.language.toLowerCase().startsWith("ru") ? "ru" : "en";
export function locale(lang: Language) {
  const t = (key: Key) => labels[key][lang === "ru" ? 1 : 0];
  const value = (key?: string) =>
    key && Object.hasOwn(labels, key) ? t(key as Key) : (key ?? t("unknown"));
  const reason = (code: string) =>
    Object.hasOwn(labels, code) ? value(code) : t("sourceError") + " · " + code;
  const stampFmt = new Intl.DateTimeFormat(lang, {
    dateStyle: "medium",
    timeStyle: "long",
    hourCycle: "h23",
  });
  const dayFmt = new Intl.DateTimeFormat(lang, { dateStyle: "medium" });
  const timeFmt = new Intl.DateTimeFormat(lang, {
    hourCycle: "h23",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    fractionalSecondDigits: 3,
  });
  const stamp = (date: string) => stampFmt.format(new Date(date));
  const day = (date: string) => dayFmt.format(new Date(date));
  const time = (date: string) => timeFmt.format(new Date(date));
  function title(e: Entry) {
    const m = e.metadata;
    if (e.source === "windows_event_log") {
      const label = e.title.split(" · ")[0];
      if (!Object.hasOwn(labels, label)) return e.title;
      return (
        value(label) +
        " · " +
        e.provider +
        " · " +
        t("message") +
        " " +
        e.sourceEventId
      );
    }
    const prefix =
      e.kind === "audio.default_changed"
        ? (m.direction === "input" ? t("inputChange") : t("outputChange")) +
          " (" +
          value(m.role) +
          ")"
        : m.endpointState
          ? t("audioDevice") + " · " + value(m.endpointState)
          : value(e.kind);
    return (
      prefix +
      " · " +
      (m.deviceName ?? (e.sourceRecordId ? t("unknown") : t("none")))
    );
  }
  return { t, value, reason, stamp, time, day, title, lang };
}
export type Locale = ReturnType<typeof locale>;
