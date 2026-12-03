import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const { onDay, doneOn, timesOf, timeDone, Todo, dayKey } = await import("./productivity.svelte");

describe("to-do days", () => {
  const today = "2026-11-06";
  const task = (date: string | undefined, done = false) => ({ id: 1, text: "x", time: "", done, date });

  it("older tasks without a date count as today", () => {
    expect(onDay(task(undefined), today, today)).toBe(true);
    expect(onDay(task(undefined), "2026-11-07", today)).toBe(false);
  });

  it("unfinished tasks from earlier days carry over to today only", () => {
    expect(onDay(task("2026-11-04"), today, today)).toBe(true);
    expect(onDay(task("2026-11-04", true), today, today)).toBe(false);
    expect(onDay(task("2026-11-04"), "2026-11-04", today)).toBe(true);
  });

  it("future tasks show only on their day", () => {
    expect(onDay(task("2026-11-08"), today, today)).toBe(false);
    expect(onDay(task("2026-11-08"), "2026-11-08", today)).toBe(true);
  });
});

describe("repeating to-dos", () => {
  // 2026-11-06 is a Friday.
  const today = "2026-11-06";
  const task = (repeat: "daily" | "weekdays" | "weekly", doneDays?: string[]) => ({
    id: 1, text: "x", time: "", done: false, date: today, repeat, doneDays,
  });

  it("daily shows every day from its start, not before", () => {
    expect(onDay(task("daily"), today, today)).toBe(true);
    expect(onDay(task("daily"), "2026-11-09", today)).toBe(true);
    expect(onDay(task("daily"), "2026-11-05", today)).toBe(false);
  });

  it("weekdays skips the weekend", () => {
    expect(onDay(task("weekdays"), "2026-11-07", today)).toBe(false);
    expect(onDay(task("weekdays"), "2026-11-08", today)).toBe(false);
    expect(onDay(task("weekdays"), "2026-11-09", today)).toBe(true);
  });

  it("weekly shows on the same weekday", () => {
    expect(onDay(task("weekly"), "2026-11-13", today)).toBe(true);
    expect(onDay(task("weekly"), "2026-11-12", today)).toBe(false);
  });

  it("is ticked off per day", () => {
    const t = task("daily", [today]);
    expect(doneOn(t, today)).toBe(true);
    expect(doneOn(t, "2026-11-07")).toBe(false);
  });

  it("does not carry over when left undone", () => {
    const old = { ...task("weekly"), date: "2026-11-04" };
    expect(onDay(old, today, today)).toBe(false);
  });
});

describe("to-dos with several times", () => {
  // Keeps the reminder timers (and their chime) from firing.
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());
  const make = (repeat?: "daily") => {
    const todo = new Todo(() => {});
    todo.add("Minum obat", "08:00 20:00", dayKey(), repeat);
    return { todo, id: todo.tasks[0].id, day: dayKey() };
  };

  it("lists the times earliest first", () => {
    expect(timesOf({ id: 1, text: "x", time: "08:00 20:00", done: false })).toEqual(["08:00", "20:00"]);
    expect(timesOf({ id: 1, text: "x", time: "", done: false })).toEqual([]);
  });

  it("is done once every time is ticked off", () => {
    for (const repeat of [undefined, "daily"] as const) {
      const { todo, id, day } = make(repeat);
      todo.toggleTime(id, "08:00", day);
      const task = () => todo.tasks[0];
      expect(timeDone(task(), day, "08:00")).toBe(true);
      expect(timeDone(task(), day, "20:00")).toBe(false);
      expect(doneOn(task(), day)).toBe(false);
      todo.toggleTime(id, "20:00", day);
      expect(doneOn(task(), day)).toBe(true);
      todo.toggleTime(id, "08:00", day);
      expect(doneOn(task(), day)).toBe(false);
      expect(timeDone(task(), day, "20:00")).toBe(true);
    }
  });

  it("ticking the whole task ticks or clears every time", () => {
    const { todo, id, day } = make("daily");
    todo.toggleTime(id, "08:00", day);
    todo.toggle(id, day);
    expect(timesOf(todo.tasks[0]).every((x) => timeDone(todo.tasks[0], day, x))).toBe(true);
    todo.toggle(id, day);
    expect(timesOf(todo.tasks[0]).some((x) => timeDone(todo.tasks[0], day, x))).toBe(false);
  });
});
