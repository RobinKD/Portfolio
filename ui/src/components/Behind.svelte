<script lang="ts">
  import type { Snippet } from "svelte";

  import { waitBehind } from "../lib/latest.svelte";

  /**
   * A section that can wait behind the page of an asset: hidden from everyone, as it was, and
   * without asking for anything.
   */
  interface Props {
    isBehind: boolean;
    children: Snippet;
  }

  let { isBehind, children }: Props = $props();

  waitBehind(() => isBehind);
</script>

<div class="view" hidden={isBehind}>{@render children()}</div>
