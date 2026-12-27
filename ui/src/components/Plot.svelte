<script lang="ts">
  import type { Trade } from "../lib/api";
  import {
    amountScale,
    dateTicks,
    dayNumber,
    type Line,
    nearest,
    path,
    type Point,
    runs,
    toDate,
    toNumber,
  } from "../lib/chart";
  import { formatAxisDate, formatTick, type Unit } from "../lib/format";
  import { language } from "../lib/settings.svelte";

  interface Props {
    dates: string[];
    lines: Line[];
    trades: Trade[];
    unit: Unit;
    fromZero: boolean;
    /** Index of the day to read. `null` is the last one, without a crosshair. */
    active: number | null;
    onread: (index: number | null) => void;
    label: string;
    /** What a screen reader says for the day to read. */
    text: string;
    description: string;
  }

  let {
    dates,
    lines,
    trades,
    unit,
    fromZero,
    active,
    onread,
    label,
    text,
    description,
  }: Props = $props();

  const id = $props.id();
  const HEIGHT = 240;
  const TOP = 12;
  const BOTTOM = HEIGHT - 28;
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

  let width = $state(0);

  const days = $derived(dates.map(dayNumber));
  const first = $derived(days[0] ?? 0);
  const last = $derived(days.at(-1) ?? 0);
  const amounts = $derived(
    [
      ...lines.flatMap(({ values }) => values),
      ...trades.map((trade) => trade.unitPrice),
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
      label: formatTick(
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
  /** Heights of the lines on the last day. */
  const ends = $derived(
    lines.map(({ values }) => {
      const value = values.at(-1);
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
    const ticks = dateTicks(first, last, right - left, widths);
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
    return [first, last].map((day) => {
      const end = place(day, style);
      const { x, half } = end;
      return { ...end, x: Math.min(Math.max(x, half), width - half) };
    });
  });

  const drawn = $derived(
    lines.map(({ values, stepped }) => {
      const points = values.map((value, index): Point | null =>
        value === null ? null : [x(days[index] ?? 0), y(toNumber(value))],
      );
      const parts = runs(points);
      return {
        points,
        stepped,
        paths: parts
          .filter((part) => part.length > 1)
          .map((part) => path(part, stepped)),
        // A day between two gaps has no line.
        alone: parts
          .filter((part) => part.length === 1)
          .map(([point]) => point),
      };
    }),
  );

  /** One marker for all those that would hide each other. */
  const markers = $derived.by(() => {
    const places: Record<string, { x: number; y: number; buy: boolean }> = {};
    for (const { date, kind, unitPrice } of trades) {
      if (unitPrice === null) continue;
      const place = {
        x: x(dayNumber(date)),
        y: y(toNumber(unitPrice)),
        buy: kind === "buy",
      };
      const near = [place.x, place.y].map((at) => Math.round(at / SAME_PLACE));
      places[`${kind} ${near.join(" ")}`] ??= place;
    }
    return Object.entries(places).map(([key, place]) => ({ key, ...place }));
  });

  const current = $derived(active ?? dates.length - 1);

  function point(event: PointerEvent & { currentTarget: Element }) {
    const { left: edge } = event.currentTarget.getBoundingClientRect();
    const part = (event.clientX - edge - left) / (right - left);
    onread(nearest(days, first + part * (last - first)));
  }

  function onkeydown(event: KeyboardEvent) {
    const end = dates.length - 1;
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
    onread(Math.min(Math.max(target, 0), end));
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
  class="plot"
  role="slider"
  tabindex="0"
  aria-label={label}
  aria-describedby={id}
  aria-valuemin={0}
  aria-valuemax={dates.length - 1}
  aria-valuenow={current}
  aria-valuetext={text}
  bind:clientWidth={width}
  onpointerdown={point}
  onpointermove={point}
  onpointerleave={(event) => {
    if (event.pointerType === "mouse") onread(null);
  }}
  {onkeydown}
>
  {#if width > 0}
    <svg {width} height={HEIGHT} aria-hidden="true">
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

      {#if active !== null}
        {const at = $derived(x(days[active] ?? 0))}
        <line class="crosshair" x1={at} x2={at} y1={TOP} y2={BOTTOM} />
      {/if}
      <!-- The first line is the main one, so it is drawn last. -->
      {#each drawn.toReversed() as { paths, alone, points, stepped }, index (index)}
        {const shown = $derived(points[current])}
        <g class="series-{drawn.length - index}">
          {#each paths as d (d)}<path class="line" {d} />{/each}
          {#each alone as single, index (index)}
            {#if single}{@render dot(single, stepped)}{/if}
          {/each}
          {#if shown}{@render dot(shown, stepped)}{/if}
        </g>
      {/each}
      {#each markers as { key, x, y, buy } (key)}
        <path
          class="trade"
          transform="translate({x} {y})"
          d={buy ? "M0 -6L6 5H-6Z" : "M0 6L6 -5H-6Z"}
        />
      {/each}
      {#if named}
        {#each lines as { name }, index (name)}
          <text x={right + 10} y={(ends[index] ?? 0) + 4}>{name}</text>
        {/each}
      {/if}
    </svg>
  {/if}
</div>
