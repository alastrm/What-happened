// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { App, today } from "./App";
import { locale } from "./locale";
import { fixture } from "./fixture";
import type { Api } from "./ipc";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it("keeps the demo label and filters, inspects and clears results", async () => {
  render(<App api={fixture} demo />);
  expect(screen.getByText(/not your PC/)).toBeTruthy();
  const search = screen.getByLabelText("Search");
  fireEvent.change(search, { target: { value: "Sample Service" } });
  fireEvent.click(screen.getByLabelText("Apply"));
  const item = await screen.findByText(/Sample Service · Event 0$/);
  fireEvent.click(item);
  expect(await screen.findByText("Publisher PID")).toBeTruthy();
  fireEvent.change(search, { target: { value: "nothing here" } });
  fireEvent.click(screen.getByLabelText("Apply"));
  expect(await screen.findByText(/No events match/)).toBeTruthy();
  fireEvent.click(screen.getByLabelText(/Clear · Today/));
  expect(await screen.findByText(/Sample Service · Event 0$/)).toBeTruthy();
  expect(screen.getByText(/not your PC/)).toBeTruthy();
});

it("does not silently substitute samples on a read failure", async () => {
  const api: Api = {
    ...fixture,
    list: async () => {
      throw Error("storage");
    },
  };
  render(<App api={api} />);
  expect(screen.getByText(/Loading history/)).toBeTruthy();
  expect(await screen.findByRole("alert")).toBeTruthy();
  expect(screen.queryByText(/Sample Service/)).toBeNull();
  expect(screen.queryByText(/not your PC/)).toBeNull();
});

it("reloads an initially empty database after notification", async () => {
  let notify = () => {};
  let empty = true;
  const api: Api = {
    ...fixture,
    async subscribe(fn) {
      notify = fn;
      return () => {};
    },
    async list(f) {
      return empty ? { items: [], nextCursor: null } : fixture.list(f);
    },
    async summary(r) {
      return {
        ...(await fixture.summary(r)),
        hasHistory: !empty,
        hasGaps: true,
      };
    },
  };
  render(<App api={api} />);
  expect(await screen.findByText(/No stored events/)).toBeTruthy();
  expect(screen.getByText(/Gaps recorded/)).toBeTruthy();
  empty = false;
  notify();
  await waitFor(() =>
    expect(screen.getByText(/Sample Service · Event 0$/)).toBeTruthy(),
  );
});

it("avoids idle history reads and detaches status notifications", async () => {
  const status = vi.fn(fixture.status);
  const list = vi.fn(fixture.list);
  const detach = vi.fn();
  let update = () => {};
  const api: Api = {
    ...fixture,
    status,
    list,
    async subscribe(_events, onStatus) {
      update = onStatus;
      return detach;
    },
  };
  vi.useFakeTimers();
  const view = render(<App api={api} demo />);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(59000);
  });
  expect(status).toHaveBeenCalledTimes(1);
  await act(async () => {
    update();
    await vi.advanceTimersByTimeAsync(1000);
  });
  expect(status).toHaveBeenCalledTimes(3);
  expect(list).toHaveBeenCalledTimes(1);
  view.unmount();
  await Promise.resolve();
  expect(detach).toHaveBeenCalledOnce();
});

it("pages the fixture without overlap", async () => {
  const f = { from: "2000", to: "2100" };
  const first = await fixture.list(f);
  const rest = await fixture.list({ ...f, cursor: first.nextCursor! });
  expect(first.items.length).toBe(50);
  expect(rest.items.length).toBe(10);
  expect(new Set([...first.items, ...rest.items].map((e) => e.id)).size).toBe(
    60,
  );
});

it("computes local calendar boundaries independently across DST", () => {
  const date = new Date(2026, 2, 8, 12);
  const range = today(date);
  expect(range.from).toBe("2026-03-08T00:00");
  expect(range.to).toBe("2026-03-09T00:00");
  const next = new Date(2026, 2, 9);
  expect(Date.parse(range.to) - Date.parse(range.from)).toBe(
    86400000 +
      (next.getTimezoneOffset() - new Date(2026, 2, 8).getTimezoneOffset()) *
        60000,
  );
});

it("localizes generated titles without translating identifiers", async () => {
  const e = await fixture.detail("60");
  const ru = locale("ru");
  expect(ru.title(e)).toBe("Пример события · Sample Service · Событие 0");
  expect(
    ru.title({
      ...e,
      source: "audio_endpoint",
      kind: "audio.default_changed",
      metadata: { direction: "input", role: "console", deviceName: "Mic A" },
    }),
  ).toBe("Смена основного устройства ввода (Консоль) · Mic A");
  expect(ru.reason("access_denied")).toBe("Доступ запрещён");
  expect(ru.reason("windows_42")).toContain("windows_42");
});
it("counts all matching pages and keeps selection on language change", async () => {
  const range = { from: "2000-01-01", to: "2100-01-01" };
  expect(
    (await fixture.histogram(range)).reduce((sum, c) => sum + c[2], 0),
  ).toBe(60);
  const histogram = vi.fn(fixture.histogram);
  const save = vi.fn(async () => {});
  render(<App api={{ ...fixture, histogram, setLanguage: save }} demo />);
  fireEvent.click(await screen.findByText(/Sample Service · Event 0$/));
  await screen.findByText("Publisher PID");
  const dialog = document.querySelector("dialog")!;
  dialog.showModal = () => {
    dialog.open = true;
  };
  dialog.close = () => {
    dialog.open = false;
  };
  fireEvent.click(screen.getByLabelText("Settings"));
  fireEvent.change(screen.getByLabelText("Language"), {
    target: { value: "ru" },
  });
  expect(await screen.findByText("PID поставщика")).toBeTruthy();
  expect(save).toHaveBeenCalledWith("ru");
  expect(histogram).toHaveBeenCalledOnce();
  expect(document.querySelectorAll(".bin.active")).toHaveLength(1);
});
