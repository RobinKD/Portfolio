<script lang="ts">
  import type { Snippet } from "svelte";

  import { toDate } from "../lib/chart";
  import { dateText, t } from "../lib/state.svelte";
  import { inside, type View } from "../lib/zoom";
  import type { Zoomed } from "../lib/zoom.svelte";
  import ZoomBar from "./ZoomBar.svelte";

  /** What few need of a chart, folded under it: the zoom, the table, and what the chart adds. */
  interface Props {
    zoom: Zoomed<unknown>;
    /** What the options act on: there is nothing to zoom in otherwise. */
    hasLines: boolean;
    /** The day that is read. `null` is the last one. */
    day: number | null;
    asTable: boolean;
    isOpen?: boolean;
    /** Before the others. */
    children?: Snippet;
    /** About the day that is read. */
    ofDay?: Snippet;
    /** What stays in view, on the same line. */
    beside?: Snippet | undefined;
  }

  let {
    zoom,
    hasLines,
    day = $bindable(),
    asTable = $bindable(),
    isOpen = $bindable(false),
    children,
    ofDay,
    beside,
  }: Props = $props();

  const texts = $derived(t().chart);

  /** The day that is read, unless another period left it out: then the chart shows the last one. */
  const readDay = $derived(
    day !== null && day >= zoom.period.first && day <= zoom.period.last
      ? day
      : null,
  );

  const dayName = (day: number) =>
    dateText(toDate(inside(day, zoom.view)).toISOString().slice(0, 10));
  /** Told while the zoom bar, which has it, is closed. */
  const zoomedDays = $derived(
    hasLines && !zoom.isWhole && !isOpen
      ? t().overview.range(dayName(zoom.view.first), dayName(zoom.view.last))
      : "",
  );

  /** The day that is read moves with the edge of the view rather than out of it. */
  function look(view: View | null) {
    zoom.show(view);
    day = readDay === null ? null : inside(readDay, zoom.view);
  }
</script>

<p class="hint" role="status">{zoomedDays}</p>
<div class="chart-foot">
  <details class={["chart-options", { first: asTable }]} bind:open={isOpen}>
    <summary>{texts.options}</summary>
    {@render children?.()}
    {#if hasLines}
      <button type="button" onclick={() => (asTable = !asTable)}>
        {asTable ? texts.chart : texts.table}
      </button>
      <ZoomBar {zoom} day={readDay ?? zoom.view.last} onview={look} />
      {#if zoom.visible.step > 1}
        <p class="hint">{texts.step(zoom.visible.step)}</p>
      {/if}
    {/if}
    {@render ofDay?.()}
  </details>
  {@render beside?.()}
</div>
