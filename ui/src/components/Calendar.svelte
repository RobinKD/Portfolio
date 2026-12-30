<script lang="ts">
  import { tick } from "svelte";

  import {
    busyAfter,
    busyBefore,
    dayAfterKey,
    type DayCounts,
    dayIn,
    addMonths,
    formatDay,
    formatMonth,
    monthNames,
    monthOf,
    type Operation,
    OPERATIONS,
    weekdayNames,
    weeksOf,
    yearsToChoose,
  } from "../lib/calendar";
  import { today } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { t } from "../lib/state.svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  /** A month with a mark for each kind of operation of a day. One day is always chosen. */
  interface Props {
    /** The days with operations. */
    counts: ReadonlyMap<string, DayCounts>;
    day: string;
    onchoose: (day: string) => void;
    /** Called when a day itself is pressed: what it holds can be out of sight. */
    onpress: () => void;
  }

  let { counts, day, onchoose, onpress }: Props = $props();

  /** Around the middle of 10 × 10 units. */
  const SHAPES: Record<Operation, string> = {
    buy: "M5 .5l4.5 8.5h-9z",
    sell: "M5 9.5L.5 1h9z",
    // Those of units sold short are hollow.
    short_sell: "M5 9.5L.5 1h9zM5 6l1.4-2.9H3.6z",
    buy_back: "M5 .5l4.5 8.5h-9zM5 4L3.6 6.9h2.8z",
    dividend: "M5 1a4 4 0 1 0 0 8 4 4 0 1 0 0-8",
    interest: "M5 0l5 5-5 5-5-5z",
    borrow_fee: "M5 0l5 5-5 5-5-5zM5 2.8L2.8 5 5 7.2 7.2 5z",
    owed_dividend:
      "M5 1a4 4 0 1 0 0 8 4 4 0 1 0 0-8M5 3.2a1.8 1.8 0 1 1 0 3.6 1.8 1.8 0 1 1 0-3.6",
  };

  const texts = $derived(t().calendar);
  const month = $derived(monthOf(day));
  const weeks = $derived(weeksOf(month, language()));
  const busy = $derived([...counts.keys()].sort());
  /** Those of the month shown. */
  const used = $derived.by(() => {
    const days = weeks.flat().map((date) => counts.get(date ?? ""));
    return OPERATIONS.filter((operation) =>
      days.some((day) => day?.[operation]),
    );
  });
  let current = $state(today());
  let grid: HTMLElement;

  const operationsOf = (day: string) =>
    OPERATIONS.filter((operation) => counts.get(day)?.[operation]);
  const describe = (day: string) =>
    [
      formatDay(day, language()),
      ...operationsOf(day).map((operation) =>
        texts.counts[operation](counts.get(day)?.[operation] ?? 0),
      ),
    ].join(", ");

  /** The day to show when going this many months further. */
  const shownDay = (months: number) =>
    dayIn(busy, monthOf(addMonths(day, months)), day);

  function showMonth(month: string) {
    onchoose(dayIn(busy, month, day));
  }

  async function onkeydown(event: KeyboardEvent) {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const next = dayAfterKey(day, event, language());
    if (next === null) return;
    event.preventDefault();
    onchoose(next);
    await tick();
    grid.querySelector<HTMLElement>("[tabindex='0']")?.focus();
  }
</script>

<!-- It can be another day when the application comes back to the front. -->
<svelte:document onvisibilitychange={() => (current = today())} />

{#snippet mark(operation: Operation)}
  <svg class={["mark", operation]} viewBox="0 0 10 10" aria-hidden="true">
    <path d={SHAPES[operation]} fill-rule="evenodd" />
  </svg>
{/snippet}

{#snippet step(label: string, icon: IconName, to: string | undefined)}
  <button
    type="button"
    aria-label={label}
    title={label}
    aria-disabled={to === undefined}
    onclick={() => {
      if (to !== undefined) onchoose(to);
    }}
  >
    <Icon name={icon} />
  </button>
{/snippet}

<div class="calendar">
  <!-- A disabled button would lose the focus, so these stay enabled and say they do nothing. -->
  <div class="month">
    {@render step(texts.previousBusy, "previousBusy", busyBefore(busy, month))}
    {@render step(texts.previous, "previous", shownDay(-1))}
    <select
      aria-label={texts.month}
      bind:value={
        () => month.slice(5),
        (chosen) => {
          showMonth(`${month.slice(0, 4)}-${chosen}`);
        }
      }
    >
      {#each monthNames(language()) as { value, label } (value)}
        <option {value}>{label}</option>
      {/each}
    </select>
    <select
      aria-label={texts.year}
      bind:value={
        () => month.slice(0, 4),
        (chosen) => {
          showMonth(`${chosen}-${month.slice(5)}`);
        }
      }
    >
      {#each yearsToChoose(busy, day, current) as year (year)}
        <option value={year}>{year}</option>
      {/each}
    </select>
    {@render step(texts.next, "next", shownDay(1))}
    {@render step(texts.nextBusy, "nextBusy", busyAfter(busy, month))}
  </div>
  <p class="spoken" role="status">{formatMonth(month, language())}</p>
  <div role="grid" aria-label={formatMonth(month, language())} bind:this={grid}>
    <div role="row">
      {#each weekdayNames(language()) as { short, long } (long)}
        <span role="columnheader" aria-label={long}>{short}</span>
      {/each}
    </div>
    {#each weeks as days, week (week)}
      <div role="row">
        {#each days as date, index (date ?? index)}
          {#if date === null}
            <span role="gridcell"></span>
          {:else}
            <span role="gridcell" aria-selected={date === day}>
              <button
                type="button"
                tabindex={date === day ? 0 : -1}
                aria-label={describe(date)}
                aria-current={date === current ? "date" : undefined}
                onclick={() => {
                  onchoose(date);
                  onpress();
                }}
                {onkeydown}
              >
                <span>{Number(date.slice(8))}</span>
                <span class="marks">
                  {#each operationsOf(date) as operation (operation)}
                    {@render mark(operation)}
                  {/each}
                </span>
              </button>
            </span>
          {/if}
        {/each}
      </div>
    {/each}
  </div>
  <!-- Each day already says its operations in words. -->
  <div class="keys" aria-hidden="true">
    {#each used as operation (operation)}
      <span>{@render mark(operation)} {texts.operations[operation]}</span>
    {/each}
  </div>
</div>
