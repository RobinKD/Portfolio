<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";

  import { HIDDEN } from "../lib/format";
  import { privacy } from "../lib/privacy.svelte";

  /** A field that stays on the page with its amount, which can be hidden until it is typed in. */
  interface Props extends HTMLInputAttributes {
    value: string;
    /** Called after each change. */
    onsave: () => void;
  }

  let { value = $bindable(), onsave, ...rest }: Props = $props();

  let isTyping = $state(false);
  const isHidden = $derived(privacy.hidden && !isTyping && value !== "");
</script>

<input
  {...rest}
  autocomplete="off"
  bind:value={
    () => (isHidden ? HIDDEN : value),
    (text) => {
      if (isHidden) return;
      value = text;
      onsave();
    }
  }
  onfocus={() => (isTyping = true)}
  onblur={() => (isTyping = false)}
/>
