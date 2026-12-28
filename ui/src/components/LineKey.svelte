<script lang="ts">
  /** Shows how a line is drawn, next to its name. */
  interface Props {
    order: number;
    stepped: boolean;
    dashed?: boolean;
  }

  let { order, stepped, dashed = false }: Props = $props();
</script>

<svg class="key series-{order}" width="28" height="14" aria-hidden="true">
  {#if stepped}
    <path class={["line", { dashed }]} d="M1 11H9V7H27" />
    <rect class="dot" x="14" y="3" width="8" height="8" />
  {:else}
    <path class={["line", { dashed }]} d="M1 11L18 5L27 7" />
    <circle class="dot" cx="18" cy="6" r="4" />
  {/if}
</svg>
