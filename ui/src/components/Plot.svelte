<script lang="ts">
  import type { Trade, TransactionKind } from "../lib/api";
  import {
    amountScale,
    dateTicks,
    dayNumber,
    type Line,
    nearest,
    path,
    type Point,
    runs,
    strokes,
    toDate,
    toNumber,
  } from "../lib/chart";
  import * as exact from "../lib/exact";
  import { formatAxisDate, formatTick, type Unit } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { move, span, type View, zoom as zoomTo } from "../lib/zoom";
  import type { Zoom } from "../lib/zoom.svelte";
  import TradeMark from "./TradeMark.svelte";

  interface Props {
    /** Also those out of view, to draw the lines up to its edges. */
    days: number[];
    /** Visible indexes, from the first to the one after the last. */
    shown: [number, number];
    zoom: Zoom;
    lines: Line[];
    trades: Trade[];
    /** Values to point out, all visible. */
    marks: { date: string; value: string }[];
    unit: Unit;
    /** The values are prices of the market, which are never hidden. */
    isPrice: boolean;
    /** Leaves room on a phone for what follows. */
    low: boolean;
    fromZero: boolean;
    /** Index of the day to read. */
    current: number;
    /** Whether the user reads it: it has a crosshair. */
    isRead: boolean;
    /** `keep` is false while a mouse or a finger only passes. */
    onread: (index: number, keep: boolean) => void;
    /** The mouse left, or the finger does something else. */
    onleave: () => void;
    onview: (view: View | null) => void;
    label: string;
    /** What a screen reader says for the day to read. */
    text: string;
    description: string;
  }

  let {
    days,
    shown,
    zoom,
    lines,
    trades,
    marks,
    isPrice,
    unit,
    low,
    fromZero,
    current,
    isRead,
    onread,
    onleave,
    onview,
    label,
    text,
    description,
  }: Props = $props();

  const id = $props.id();
  const HEIGHT = $derived(low ? 152 : 240);
  const TOP = 12;
  const BOTTOM = $derived(HEIGHT - 28);
  /** About the width of a digit of the labels, on the wide side. */
  const LETTER = 7.5;
  /** Names fit next to the ends of the lines from this width on. */
  const WIDE = 600;
  /** Height of a label. */
  const LABEL = 16;
  /** Keys that move by several days. */
  const PAGE = 10;
  /** Markers closer than this look like one. */
  const SAME_PLACE = 3;
  /** How many times more days a key shows or hides, and a pixel of a wheel with Ctrl. */
  const KEY_ZOOM = 2;
  const WHEEL_ZOOM = 1.002;
  /** Pixels of a line, for wheels that count in lines, and the most that one event may count. */
  const WHEEL_LINE = 16;
  const WHEEL_MAX = 300;
  /** Fingers closer than this do not tell a direction or a distance. */
  const CLOSE = 24;

  let width = $state(0);
  let plot: HTMLElement | undefined;

  const first = $derived(zoom.view.first);
  const last = $derived(zoom.view.last);
  /** Those in view, and the next one on each side: the lines go on out of view. */
  const from = $derived(Math.max(shown[0] - 1, 0));
  const to = $derived(Math.min(shown[1] + 1, days.length));
  /** Without a day in view yet, the line between its neighbours is all there is. */
  const scaled = $derived<[number, number]>(
    shown[1] - shown[0] > 1 ? shown : [from, to],
  );
  const amounts = $derived(
    [
      ...lines.flatMap(({ values }) => values.slice(...scaled)),
      ...trades.map((trade) => trade.unitPrice),
      ...marks.map(({ value }) => value),
    ]
      .filter((amount) => amount !== null)
      .map(toNumber),
  );
  const scale = $derived(amountScale(amounts, fromZero));
  const magnitude = $derived(
    Math.floor(
      Math.log10(Math.max(Math.abs(scale.low), Math.abs(scale.high))) + 1e-9,
    ),
  );
  const rows = $derived(
    scale.ticks.map(({ value, text }) => ({
      value,
      label: (isPrice ? exact.formatTick : formatTick)(
        text,
        unit,
        { exponent: scale.exponent, magnitude },
        language(),
      ),
    })),
  );

  const longest = (labels: string[]) =>
    Math.max(...labels.map((label) => label.length), 0) * LETTER;
  const left = $derived(longest(rows.map((row) => row.label)) + 12);
  const y = $derived(
    (value: number) =>
      BOTTOM -
      ((value - scale.low) / (scale.high - scale.low)) * (BOTTOM - TOP),
  );
  /** Heights of the lines on the last visible day. */
  const ends = $derived(
    lines.map(({ values }) => {
      const value = values[shown[1] - 1];
      return typeof value === "string" ? y(toNumber(value)) : null;
    }),
  );
  /** Beside each other or not at all: the legend names the lines too. */
  const named = $derived.by(() => {
    const [a, b] = ends;
    const apart =
      typeof a === "number" &&
      typeof b === "number" &&
      Math.abs(a - b) >= LABEL;
    return width >= WIDE && lines.length === 2 && apart;
  });
  const right = $derived(
    width - (named ? longest(lines.map((line) => line.name)) + 12 : 8),
  );
  const x = $derived((day: number) =>
    first === last
      ? (left + right) / 2
      : left + ((day - first) / (last - first)) * (right - left),
  );

  const columns = $derived.by(() => {
    const text = (day: number, style: "day" | "month" | "year") =>
      formatAxisDate(toDate(day), style, language());
    const gap = 16;
    const widths = {
      day: 6 * LETTER + gap,
      month: 10 * LETTER + gap,
      year: 4 * LETTER + gap,
    };
    const ends = [Math.ceil(first), Math.floor(last)] as const;
    const ticks = dateTicks(...ends, right - left, widths);
    const place = (day: number, style: typeof ticks.style) => {
      const label = text(day, style);
      return { x: x(day), label, half: longest([label]) / 2 };
    };
    const round = ticks.days
      .map((day) => place(day, ticks.style))
      .filter(({ x, half }) => x - half >= 0 && x + half <= width);
    if (round.length > 1 || first === last) return round;
    // A single mark does not tell how long the period is, but its two ends do.
    const style = ticks.style === "year" ? "month" : "day";
    return ends.map((day) => {
      const end = place(day, style);
      const { x, half } = end;
      return { ...end, x: Math.min(Math.max(x, half), width - half) };
    });
  });

  const isVisible = ([x]: Point) => x >= left - 1 && x <= right + 1;

  const drawn = $derived(
    lines.map(({ values, stepped, dashed }) => {
      const points = values
        .slice(from, to)
        .map((value, index): Point | null =>
          value === null
            ? null
            : [x(days[from + index] ?? 0), y(toNumber(value))],
        );
      const parts = runs(points);
      return {
        points,
        stepped,
        paths: strokes(points, dashed?.slice(from, to)).map((part) => ({
          d: path(part.points, stepped),
          dashed: part.dashed,
        })),
        // A day between two gaps has no line.
        alone: parts
          .filter((part) => part.length === 1)
          .map(([point]) => point)
          .filter((point) => point && isVisible(point)),
      };
    }),
  );

  /** One marker for all those that would hide each other. */
  const markers = $derived.by(() => {
    const places: Record<
      string,
      { x: number; y: number; kind: TransactionKind }
    > = {};
    for (const { date, kind, unitPrice } of trades) {
      if (unitPrice === null) continue;
      const place = {
        x: x(dayNumber(date)),
        y: y(toNumber(unitPrice)),
        kind,
      };
      const near = [place.x, place.y].map((at) => Math.round(at / SAME_PLACE));
      places[`${kind} ${near.join(" ")}`] ??= place;
    }
    return Object.entries(places).map(([key, place]) => ({ key, ...place }));
  });

  type At = { clientX: number };

  /** Where this is on the date axis: 0 on the first visible day, 1 on the last. */
  function partAt({ clientX }: At): number {
    const { left: edge } = plot?.getBoundingClientRect() ?? { left: 0 };
    return (clientX - edge - left) / (right - left);
  }

  /** The day at this place, with a fraction. */
  const dayAt = (event: At) => first + partAt(event) * (last - first);

  function point(event: At, keep: boolean) {
    if (shown[0] >= shown[1]) return;
    const index = nearest(days.slice(...shown), dayAt(event));
    onread(shown[0] + index, keep);
  }

  /** Fingers on the chart. One reads the days; two move and zoom, until both are lifted. */
  const fingers: Record<number, { clientX: number; clientY: number }> = {};
  /** The view, the day between two fingers and their distance when the second one arrived. */
  let pinch: { view: View; day: number; distance: number } | null = null;
  let moved = false;

  function between() {
    const [a, b] = Object.values(fingers);
    if (!a || !b) return null;
    const apart = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
    return {
      clientX: (a.clientX + b.clientX) / 2,
      distance: Math.max(apart, CLOSE),
    };
  }

  function onpointerdown(event: PointerEvent) {
    if (event.pointerType !== "touch") {
      point(event, true);
      return;
    }
    fingers[event.pointerId] = event;
    const middle = between();
    if (!middle) {
      point(event, false);
    } else if (!pinch) {
      // The first finger did not come to read.
      if (!moved) onleave();
      moved = true;
      const { distance } = middle;
      pinch = { view: zoom.view, day: dayAt(middle), distance };
    }
  }

  function onpointermove(event: PointerEvent) {
    if (event.pointerType !== "touch") {
      point(event, false);
      return;
    }
    if (!(event.pointerId in fingers)) return;
    fingers[event.pointerId] = event;
    const middle = between();
    if (!middle || !pinch) {
      if (!moved) point(event, false);
      return;
    }
    // The day that was between the fingers stays there, whatever the distance becomes.
    const { view, day, distance } = pinch;
    const closer = distance / middle.distance;
    const length = Math.min(span(view) * closer, span(zoom.period));
    const start = day - partAt(middle) * length;
    onview(zoomTo({ first: start, last: start + length }, zoom.period, 1, day));
  }

  function lift(event: PointerEvent, isRead: boolean) {
    if (!(event.pointerId in fingers)) return;
    // eslint-disable-next-line @typescript-eslint/no-dynamic-delete -- the key is a number
    delete fingers[event.pointerId];
    pinch = null;
    if (!moved) {
      if (isRead) point(event, true);
      else onleave();
    }
    if (Object.keys(fingers).length === 0) moved = false;
  }

  /** What the web engine would do by itself unless these listeners, which are not passive, stop it. */
  function takeOver(element: HTMLElement) {
    plot = element;
    // Two fingers would also scroll the page. One still does, up and down.
    const onfingers = (event: TouchEvent) => {
      if (event.targetTouches.length > 1 && event.cancelable)
        event.preventDefault();
    };
    const options = { passive: false };
    element.addEventListener("touchstart", onfingers, options);
    element.addEventListener("touchmove", onfingers, options);
    element.addEventListener("wheel", onwheel, options);
    return () => {
      element.removeEventListener("touchstart", onfingers);
      element.removeEventListener("touchmove", onfingers);
      element.removeEventListener("wheel", onwheel);
    };
  }

  /** With Ctrl it zooms, like a pinch on a trackpad; sideways it moves; else it scrolls the page. */
  function onwheel(event: WheelEvent) {
    const { view, period } = zoom;
    const pixels = (delta: number) => {
      const size =
        event.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? 1 : WHEEL_LINE;
      return Math.min(Math.max(delta * size, -WHEEL_MAX), WHEEL_MAX);
    };
    const { deltaX, deltaY } = event;
    if (event.ctrlKey) {
      event.preventDefault();
      const day = Math.min(Math.max(dayAt(event), view.first), view.last);
      onview(zoomTo(view, period, WHEEL_ZOOM ** pixels(deltaY), day));
      return;
    }
    const isSideways = Math.abs(deltaX) > Math.abs(deltaY);
    const sideways = isSideways ? deltaX : event.shiftKey ? deltaY : 0;
    if (sideways === 0 || zoom.isWhole) return;
    event.preventDefault();
    onview(
      move(view, period, (pixels(sideways) / (right - left)) * span(view)),
    );
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const { view, period } = zoom;
    const factor = { "+": 1 / KEY_ZOOM, "=": 1 / KEY_ZOOM, "-": KEY_ZOOM }[
      event.key
    ];
    if (factor !== undefined) {
      event.preventDefault();
      onview(zoomTo(view, period, factor, days[current] ?? view.last));
      return;
    }
    const end = days.length - 1;
    const target = {
      ArrowLeft: current - 1,
      ArrowDown: current - 1,
      ArrowRight: current + 1,
      ArrowUp: current + 1,
      PageDown: current - PAGE,
      PageUp: current + PAGE,
      Home: 0,
      End: end,
    }[event.key];
    if (target === undefined) return;
    event.preventDefault();
    onread(Math.min(Math.max(target, 0), end), true);
  }
</script>

{#snippet dot([cx, cy]: Point, stepped: boolean)}
  {#if stepped}
    <rect class="dot" x={cx - 4} y={cy - 4} width="8" height="8" />
  {:else}
    <circle class="dot" {cx} {cy} r="4" />
  {/if}
{/snippet}

<p {id} class="spoken">{description}</p>
<div
  class={["plot", { low }]}
  role="slider"
  tabindex="0"
  aria-label={label}
  aria-describedby={id}
  aria-valuemin={0}
  aria-valuemax={days.length - 1}
  aria-valuenow={current}
  aria-valuetext={text}
  bind:clientWidth={width}
  {onpointerdown}
  {onpointermove}
  onpointerup={(event) => {
    lift(event, true);
  }}
  onpointercancel={(event) => {
    lift(event, false);
  }}
  onpointerleave={(event) => {
    if (event.pointerType === "mouse") onleave();
  }}
  {onkeydown}
  {@attach takeOver}
>
  {#if width > 0}
    <svg {width} height={HEIGHT} aria-hidden="true">
      <clipPath id="{id}-view">
        <rect
          x={left - 1}
          y="0"
          width={Math.max(right - left + 2, 0)}
          height={HEIGHT}
        />
      </clipPath>
      {#each rows as { value, label } (value)}
        <line
          class={fromZero && value === 0 ? "zero" : "grid"}
          x1={left}
          x2={right}
          y1={y(value)}
          y2={y(value)}
        />
        <text x={left - 6} y={y(value) + 4} text-anchor="end">{label}</text>
      {/each}
      {#each columns as column (column.x)}
        <text x={column.x} y={HEIGHT - 8} text-anchor="middle">
          {column.label}
        </text>
      {/each}

      {#if isRead}
        {const at = $derived(x(days[current] ?? 0))}
        <line class="crosshair" x1={at} x2={at} y1={TOP} y2={BOTTOM} />
      {/if}
      <!-- The first line is the main one, so it is drawn last. -->
      {#each drawn.toReversed() as { paths, alone, points, stepped }, index (index)}
        {const read = $derived(points[current - from])}
        <g class="series-{drawn.length - index}">
          <g clip-path="url(#{id}-view)">
            {#each paths as { d, dashed }, index (index)}
              <path class={["line", { dashed }]} {d} />
            {/each}
          </g>
          {#each alone as single, index (index)}
            {#if single}{@render dot(single, stepped)}{/if}
          {/each}
          {#if read && isVisible(read)}{@render dot(read, stepped)}{/if}
        </g>
      {/each}
      {#each marks as { date, value } (date)}
        <path
          class="mark"
          transform="translate({x(dayNumber(date))} {y(toNumber(value))})"
          d="M0 -5L5 0L0 5L-5 0Z"
        />
      {/each}
      {#each markers as { key, x, y, kind } (key)}
        <TradeMark {kind} {x} {y} />
      {/each}
      {#if named}
        {#each lines as { name }, index (name)}
          <text x={right + 10} y={(ends[index] ?? 0) + 4}>{name}</text>
        {/each}
      {/if}
    </svg>
  {/if}
</div>
