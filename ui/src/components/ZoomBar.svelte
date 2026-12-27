<script lang="ts">
  import { toDate } from "../lib/chart";
  import { dateText, t } from "../lib/state.svelte";
  import { canZoomIn, inside, type View, zoom as zoomTo } from "../lib/zoom";
  import type { Zoom } from "../lib/zoom.svelte";

  interface Props {
    zoom: Zoom;
    /** The day being read, which stays at the same place. */
    day: number;
    onview: (view: View | null) => void;
  }

  let { zoom, day, onview }: Props = $props();

  const texts = $derived(t().chart);
  const text = (day: number) =>
    dateText(toDate(inside(day, zoom.view)).toISOString().slice(0, 10));

  // A disabled button would lose the focus, so these stay enabled and say they do nothing.
  const buttons = $derived([
    {
      label: "−",
      name: texts.zoomOut,
      off: zoom.isWhole,
      view: () => zoomTo(zoom.view, zoom.period, 2, day),
    },
    {
      label: "+",
      name: texts.zoomIn,
      off: !canZoomIn(zoom.view, zoom.period),
      view: () => zoomTo(zoom.view, zoom.period, 0.5, day),
    },
    {
      label: texts.seeAll,
      name: undefined,
      off: zoom.isWhole,
      view: () => null,
    },
  ]);
</script>

<div class="zoom">
  <span role="status">
    {t().overview.range(text(zoom.view.first), text(zoom.view.last))}
  </span>
  <div>
    {#each buttons as { label, name, off, view }, index (index)}
      <button
        type="button"
        aria-label={name}
        title={name}
        aria-disabled={off}
        onclick={() => {
          if (!off) onview(view());
        }}
      >
        {label}
      </button>
    {/each}
  </div>
</div>
