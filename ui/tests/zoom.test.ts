import { mockIPC } from "@tauri-apps/api/mocks";
import {
  createEvent,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import Evolution from "../src/components/Evolution.svelte";
import { dayNumber, toDate } from "../src/lib/chart";
import { settings } from "../src/lib/settings.svelte";
import { entities } from "../src/lib/state.svelte";
import {
  canZoomIn,
  finer,
  fit,
  inside,
  move,
  reveal,
  visible,
  zoom,
} from "../src/lib/zoom";

const PERIOD = { first: 0, last: 1000 };

describe("a view", () => {
  it("keeps the chosen day at its place, inside the period", () => {
    const half = zoom(PERIOD, PERIOD, 0.5, 200);
    expect(half).toEqual({ first: 100, last: 600 });
    expect(zoom({ first: 100, last: 600 }, PERIOD, 0.5, 1000)).toEqual({
      first: 550,
      last: 800,
    });
    // Its place would be out of the period.
    expect(zoom({ first: 100, last: 600 }, PERIOD, 1.8, 600)).toEqual({
      first: 0,
      last: 900,
    });
    expect(zoom({ first: 100, last: 600 }, PERIOD, 2, 300)).toBeNull();
  });

  it("shows at least a week, or the days there are", () => {
    const week = zoom({ first: 100, last: 110 }, PERIOD, 0.01, 110);
    expect(week).toEqual({ first: 103, last: 110 });
    expect(canZoomIn({ first: 103, last: 110 }, PERIOD)).toBe(false);
    expect(canZoomIn(PERIOD, PERIOD)).toBe(true);
    for (const last of [0, 3]) {
      const short = { first: 0, last };
      expect(canZoomIn(short, short)).toBe(false);
      expect(zoom(short, short, 0.5, 0)).toBeNull();
    }
  });

  it("moves up to the ends of the period, and only as needed for a day", () => {
    const view = { first: 100, last: 200 };
    expect(move(view, PERIOD, 5000)).toEqual({ first: 900, last: 1000 });
    expect(move(view, PERIOD, -5000)).toEqual({ first: 0, last: 100 });
    expect(reveal(view, PERIOD, 150)).toEqual(view);
    expect(reveal(view, PERIOD, 201)).toEqual({ first: 101, last: 201 });
    expect(reveal(view, PERIOD, 99)).toEqual({ first: 99, last: 199 });
    expect(inside(500, { first: 1.5, last: 9.5 })).toBe(9);
  });

  it("follows a period that changes", () => {
    const view = { first: 900, last: 1000 };
    expect(fit(view, { first: 0, last: 950 })).toEqual({
      first: 850,
      last: 950,
    });
    expect(fit(view, { first: 990, last: 1001 })).toBeNull();
  });

  it("finds its days", () => {
    const days = [0, 10, 20, 30];
    expect(visible(days, { first: 9.5, last: 20 })).toEqual([1, 3]);
    expect(visible(days, { first: 21, last: 29 })).toEqual([3, 3]);
    expect(visible(days, { first: 0, last: 30 })).toEqual([0, 4]);
  });

  it("asks for finer points only if there are some, with spare days", () => {
    const period = { first: 0, last: 3000 };
    expect(finer({ first: 100, last: 1000 }, period, 8)).toEqual({
      first: 100,
      last: 1000,
    });
    // One value every three days in both cases.
    expect(finer({ first: 100, last: 1000 }, period, 3)).toBeNull();
    const week = finer({ first: 1000.5, last: 1007.5 }, period, 8);
    expect(week).toEqual({ first: 805, last: 1204 });
    expect(finer({ first: 0, last: 7 }, period, 8)).toEqual({
      first: 0,
      last: 399,
    });
    expect(finer({ first: 2993, last: 3000 }, period, 8)).toEqual({
      first: 2601,
      last: 3000,
    });
    expect(finer({ first: 0, last: 7 }, { first: 0, last: 300 }, 1)).toBeNull();
  });
});

const FIRST = "2020-01-01";
const text = (day: number) => toDate(day).toISOString().slice(0, 10);

/** 3,000 days whose value is their number, like the engine samples them. */
function series(visible?: { start: string; end: string }, factor = 1) {
  const start = dayNumber(FIRST);
  const first = visible ? dayNumber(visible.start) : start;
  const last = visible ? dayNumber(visible.end) : start + 3000;
  const step = Math.max(1, Math.ceil((last - first) / 399));
  const points = [];
  for (let day = first; ; day = Math.min(day + step, last)) {
    const value = String((day - start) * factor);
    const amounts = { marketValue: value, investedCapital: "0" };
    points.push({
      date: text(day),
      value: { ...amounts, netGain: value, returnPercent: "1" },
    });
    if (day === last) break;
  }
  return {
    step,
    points,
    uncertain: false,
    old: [],
    oldRates: [],
    oldOpening: [],
  };
}

type Args = {
  period: { kind: string };
  account?: string;
  visible?: { start: string; end: string };
};
let asked: Args[];

const slider = () => screen.findByRole("slider");
const spoken = async () => (await slider()).getAttribute("aria-valuetext");
const range = () => screen.getByText(/^From /).textContent.trim();
const click = (name: string) =>
  userEvent.click(screen.getByRole("button", { name }));
const answer = (handler: (args: Args) => unknown) => {
  mockIPC((_, args) => {
    asked.push(args as unknown as Args);
    return handler(args as unknown as Args);
  });
};
const WHOLE = "From Jan 1, 2020 to Mar 19, 2028";

beforeEach(() => {
  asked = [];
  Object.assign(settings, { language: "en", period: "all", currency: "EUR" });
  entities.accounts = ["a1", "a2"].map((id) => ({
    id,
    name: id,
    currency: "EUR" as const,
  }));
});

/** With the options of the chart open: they have the zoom bar and the table. */
async function show() {
  const shown = render(Evolution, { scope: {}, currency: "EUR", version: {} });
  await userEvent.click(screen.getByText("Chart options"));
  await waitFor(() => {
    expect(document.querySelector("details")?.open).toBe(true);
  });
  return shown;
}

describe("the zoom of a chart", () => {
  it("shows more days with the buttons, and says which", async () => {
    answer(({ visible }) => series(visible));
    await show();
    await slider();
    expect(range()).toBe(WHOLE);
    screen.getByText("One value every 8 days");
    const buttons = ["Zoom out", "See all", "Zoom in"].map((name) =>
      screen.getByRole("button", { name }),
    );
    const off = () => buttons.map((button) => button.ariaDisabled);
    expect(off()).toEqual(["true", "true", "false"]);

    await click("Zoom in");
    // Around the last day, which is the one being read.
    expect(range()).toBe("From Feb 9, 2024 to Mar 19, 2028");
    await screen.findByText("One value every 4 days");
    expect(asked.at(-1)?.visible).toEqual({
      start: "2024-02-09",
      end: "2028-03-19",
    });
    for (let press = 0; press < 12; press += 1) await click("Zoom in");
    expect(range()).toBe("From Mar 12, 2028 to Mar 19, 2028");
    expect(off()).toEqual(["false", "false", "true"]);
    // The button at its limit keeps the focus and does nothing.
    expect(document.activeElement).toBe(buttons[2]);
    await waitFor(() => {
      expect(screen.queryByText(/^One value every/)).toBeNull();
    });
    // The steps on the way were not asked for.
    expect(asked.length).toBeLessThan(6);

    await click("Show as table");
    const rows = () =>
      within(screen.getByRole("table")).getAllByRole("rowheader");
    expect(rows()).toHaveLength(8);
    await click("See all");
    expect(range()).toBe(WHOLE);
    expect(rows()).toHaveLength(100);
    screen.getByText("One value every 8 days");
  });

  it("works with the options closed, and then says which days are shown", async () => {
    answer(({ visible }) => series(visible));
    await show();
    await userEvent.click(screen.getByText("Chart options"));
    await waitFor(() => {
      expect(document.querySelector("details")?.open).toBe(false);
    });
    const told = () =>
      screen
        .getAllByRole("status")
        .filter((status) => !status.closest("details"))
        .map((status) => status.textContent);
    expect(told()).toEqual([""]);
    (await slider()).focus();
    await userEvent.keyboard("+");
    expect(told()).toEqual(["From Feb 9, 2024 to Mar 19, 2028"]);
  });

  it("follows the day being read with the keyboard", async () => {
    answer(({ visible }) => series(visible));
    await show();
    (await slider()).focus();
    await userEvent.keyboard("{Home}");
    for (let press = 0; press < 9; press += 1) await userEvent.keyboard("+");
    expect(range()).toBe("From Jan 1, 2020 to Jan 8, 2020");
    await waitFor(() => {
      expect(asked.at(-1)?.visible).toEqual({
        start: "2020-01-01",
        end: "2021-02-03",
      });
    });
    await screen.findAllByRole("status");
    await waitFor(async () => {
      await userEvent.keyboard("{Home}{ArrowRight}");
      expect(await spoken()).toContain("Jan 2, 2020, Market value €1.00");
    });
    for (let press = 0; press < 7; press += 1)
      await userEvent.keyboard("{ArrowRight}");
    expect(await spoken()).toContain("Jan 9, 2020, Market value €8.00");
    // The view moved with the day, without asking for days already known.
    expect(range()).toBe("From Jan 2, 2020 to Jan 9, 2020");
    await userEvent.keyboard("-");
    expect(range()).toBe("From Jan 1, 2020 to Jan 15, 2020");
    expect(await spoken()).toContain("Jan 9, 2020");
  });

  it("zooms at the pointer with Ctrl, and leaves a plain wheel to the page", async () => {
    answer(({ visible }) => series(visible));
    await show();
    const chart = await slider();
    const wheel = async (init: WheelEventInit) => {
      const event = createEvent.wheel(chart, init);
      Object.defineProperty(event, "ctrlKey", { value: init.ctrlKey ?? false });
      await fireEvent(chart, event);
      return event.defaultPrevented;
    };
    expect(await wheel({ deltaY: 100 })).toBe(false);
    expect(await wheel({ deltaY: 100, shiftKey: true })).toBe(false);
    expect(range()).toBe(WHOLE);
    // On the left of the chart: the first day stays.
    expect(await wheel({ deltaY: -300, ctrlKey: true, clientX: -1000 })).toBe(
      true,
    );
    expect(range()).toBe("From Jan 1, 2020 to Jul 5, 2024");
    expect(await wheel({ deltaY: 100 })).toBe(false);
    expect(await wheel({ deltaY: 100, shiftKey: true })).toBe(true);
    const after = range();
    expect(after).toMatch(/^From .* 2020 to .* 2025$/);
    expect(await wheel({ deltaX: -300 })).toBe(true);
    expect(range()).toBe("From Jan 1, 2020 to Jul 5, 2024");
  });

  it("keeps the known points until finer ones arrive, and drops a late answer", async () => {
    const answers: ((factor: number) => void)[] = [];
    answer(({ visible }) =>
      visible
        ? new Promise((resolve) => {
            answers.push((factor) => {
              resolve(series(visible, factor));
            });
          })
        : series(),
    );
    await show();
    await slider();
    await click("Zoom in");
    await waitFor(() => {
      expect(answers).toHaveLength(1);
    });
    const value = "Mar 19, 2028, Market value €3,000.00";
    expect(await spoken()).toContain(value);
    expect((await slider()).closest(".waiting")).toBeNull();
    screen.getByText("One value every 8 days");

    await click("Zoom in");
    await new Promise((resolve) => setTimeout(resolve, 300));
    // One question at a time.
    expect(answers).toHaveLength(1);
    answers[0]?.(1000);
    await waitFor(() => {
      expect(answers).toHaveLength(2);
    });
    expect(await spoken()).toContain(value);
    answers[1]?.(2);
    await waitFor(async () => {
      expect(await spoken()).toContain("Mar 19, 2028, Market value €6,000.00");
    });
  });

  it("starts again with another period or account, not with another measure or an update", async () => {
    let factor = 1;
    answer(({ visible }) => series(visible, factor));
    const { rerender } = await show();
    await slider();
    await click("Zoom in");
    const zoomed = range();
    expect(zoomed).not.toBe(WHOLE);
    (await slider()).focus();
    await userEvent.keyboard("{ArrowLeft}");
    expect(await spoken()).toContain("Mar 11, 2028, Market value €2,992.00");

    factor = 2;
    await rerender({ version: {} });
    await waitFor(async () => {
      expect(await spoken()).toContain("Mar 11, 2028, Market value €5,984.00");
    });
    expect(range()).toBe(zoomed);
    expect(document.activeElement).toBe(await slider());
    const select = (label: string, option: string) =>
      userEvent.selectOptions(screen.getByLabelText(label), option);
    await select("Chart", "Net gain over the whole history");
    expect(range()).toBe(zoomed);

    await rerender({ scope: { account: "a2" } });
    await waitFor(() => {
      expect(range()).toBe(WHOLE);
    });
    await click("Zoom in");
    expect(range()).toBe(zoomed);
    await click("One year");
    await waitFor(() => {
      expect(range()).toBe(WHOLE);
    });
    // The zoom of the earlier period is forgotten too.
    await rerender({ scope: { account: "a1" } });
    await click("All, since the first transaction, income or known balance");
    await rerender({ scope: { account: "a2" } });
    await waitFor(() => {
      expect(range()).toBe(WHOLE);
    });
  });

  it("zooms around the day it shows once another period left out the one read", async () => {
    const YEAR = { start: "2027-03-20", end: "2028-03-19" };
    answer(({ period, visible }) =>
      series(visible ?? (period.kind === "all" ? undefined : YEAR)),
    );
    await show();
    (await slider()).focus();
    await userEvent.keyboard("{Home}");
    await click("One year");
    await waitFor(() => {
      expect(range()).toBe("From Mar 20, 2027 to Mar 19, 2028");
    });
    expect(await spoken()).toContain("Mar 19, 2028");
    await click("Zoom in");
    expect(range()).toMatch(/ to Mar 19, 2028$/);
    expect(await spoken()).toContain("Mar 19, 2028");
  });

  it("says when the finer points can't be read, and does not insist", async () => {
    answer(({ visible }) => {
      if (visible) throw { code: "overflow" } as unknown as Error;
      return series();
    });
    await show();
    await slider();
    await click("Zoom in");
    await screen.findByText(/too large/);
    expect(asked).toHaveLength(2);
    await click("See all");
    expect(screen.queryByText(/too large/)).toBeNull();
  });

  it("stops asking once the chart is closed", async () => {
    answer(({ visible }) => series(visible));
    const { unmount } = await show();
    await slider();
    await click("Zoom in");
    await screen.findByText("One value every 4 days");
    // During the pause after an answer.
    for (let press = 0; press < 3; press += 1) await click("Zoom in");
    unmount();
    const { length } = asked;
    await new Promise((resolve) => setTimeout(resolve, 600));
    expect(asked).toHaveLength(length);
  });

  it("moves with two fingers, and forgets the day the first one touched", async () => {
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(
      new DOMRect(0, 0, 700, 240),
    );
    answer(({ visible }) => series(visible));
    await show();
    const chart = await slider();
    const finger = async (type: string, pointerId: number, clientX: number) => {
      const event = new MouseEvent(type, { bubbles: true, clientX });
      Object.assign(event, { pointerType: "touch", pointerId });
      await fireEvent(chart, event);
    };
    const before = await spoken();
    await finger("pointerdown", 1, 300);
    expect(await spoken()).not.toBe(before);
    await finger("pointerdown", 2, 400);
    expect(await spoken()).toBe(before);
    await finger("pointermove", 1, 200);
    await finger("pointermove", 2, 500);
    expect(range()).toMatch(/2023 to .*2025$/);
    const zoomed = range();
    await finger("pointermove", 1, 100);
    await finger("pointermove", 2, 400);
    expect(range()).not.toBe(zoomed);
    // The finger that is left does not read.
    await finger("pointerup", 1, 100);
    const moved = [range(), await spoken()];
    await finger("pointermove", 2, 300);
    expect([range(), await spoken()]).toEqual(moved);
    await finger("pointerup", 2, 300);
    await finger("pointerdown", 3, 300);
    await finger("pointerup", 3, 300);
    expect(await spoken()).not.toBe(moved[1]);
    vi.restoreAllMocks();
  });
});
