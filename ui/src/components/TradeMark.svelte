<script lang="ts">
  import type { TransactionKind } from "../lib/api";

  /** A transaction on a chart. It points down when units leave, and is hollow for those borrowed. */
  interface Props {
    kind: TransactionKind;
    x: number;
    y: number;
  }

  let { kind, x, y }: Props = $props();

  const comesIn = $derived(kind === "buy" || kind === "buy_back");
  const isShort = $derived(kind === "short_sell" || kind === "buy_back");
</script>

<path
  class={["trade", { short: isShort }]}
  transform="translate({x} {y})"
  d={comesIn ? "M0 -6L6 5H-6Z" : "M0 6L6 -5H-6Z"}
/>
