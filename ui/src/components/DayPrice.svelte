<script lang="ts">
  import type { Price } from "../lib/api";
  import { dayNumber, toDate } from "../lib/chart";
  import { dateText, t } from "../lib/state.svelte";
  import type { View } from "../lib/zoom";

  /** What to do with the price of the day being read, and how to read any other day. */
  interface Props {
    date: string;
    period: View;
    /** The price used on this day: its own, or the last one before. */
    used: Price | undefined;
    /** Whether its own price was deleted by hand. */
    isDeleted: boolean;
    /** Whether a source gives the prices of the asset. */
    isLinked: boolean;
    onread: (day: number) => void;
    onadd: (date: string) => void;
    onedit: (price: Price) => void;
    ondelete: (price: Price) => void;
    onrestore: (date: string) => void;
  }

  let {
    date,
    period,
    used,
    isDeleted,
    isLinked,
    onread,
    onadd,
    onedit,
    ondelete,
    onrestore,
  }: Props = $props();

  const texts = $derived(t().market);
  const day = $derived(dayNumber(date));
  const own = $derived(used?.date === date ? used : undefined);
  const restorable = $derived(isLinked && (own ? !own.fetched : isDeleted));

  let main: HTMLButtonElement;

  /** For the keyboard, when the button it was on is gone. */
  export function focus() {
    main.focus();
  }
</script>

{#snippet step(label: string, name: string, days: number, off: boolean)}
  <button
    type="button"
    aria-label={name}
    title={name}
    aria-disabled={off}
    onclick={() => {
      if (!off) onread(day + days);
    }}
  >
    {label}
  </button>
{/snippet}

<div class="day" role="group" aria-label={texts.day}>
  <div class="step">
    {@render step("‹", texts.previousDay, -1, day <= period.first)}
    <input
      type="date"
      aria-label={texts.day}
      value={date}
      min={toDate(period.first).toISOString().slice(0, 10)}
      max={toDate(period.last).toISOString().slice(0, 10)}
      onchange={({ currentTarget: { value } }) => {
        // Typing a year goes through others, far from the period.
        const chosen = dayNumber(value);
        if (chosen >= period.first && chosen <= period.last) onread(chosen);
      }}
      onblur={({ currentTarget }) => (currentTarget.value = date)}
    />
    {@render step("›", texts.nextDay, 1, day >= period.last)}
  </div>
  <p class="hint">
    {#if own}
      {own.fetched ? texts.origins.fetched : texts.origins.manual}
    {:else}
      {isDeleted ? texts.deletedDay : texts.noOwnPrice}
      {used ? texts.usedInstead(dateText(used.date)) : texts.noneBefore}
    {/if}
  </p>
  <div class="actions start">
    <!-- Always there, so that it keeps the focus after a change. -->
    <button
      type="button"
      bind:this={main}
      onclick={() => {
        if (own) onedit(own);
        else onadd(date);
      }}
    >
      {own ? texts.editThis : texts.addThis}
    </button>
    {#if own}
      <button
        type="button"
        aria-label={texts.deleteThis}
        onclick={() => {
          ondelete(own);
        }}
      >
        {t().actions.delete}
      </button>
    {:else if used}
      <button
        type="button"
        onclick={() => {
          onedit(used);
        }}
      >
        {texts.editOther(dateText(used.date))}
      </button>
    {/if}
    {#if restorable}
      <button
        type="button"
        onclick={() => {
          onrestore(date);
        }}
      >
        {texts.restore}
      </button>
    {/if}
  </div>
</div>
