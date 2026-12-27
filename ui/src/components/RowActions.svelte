<script lang="ts">
  import { t } from "../lib/state.svelte";

  interface Props {
    /** Name of the row, for screen readers. */
    name: string;
    onedit: () => void;
    ondelete: () => void;
  }

  let { name, onedit, ondelete }: Props = $props();
</script>

<button aria-label={t().actions.of(t().actions.edit, name)} onclick={onedit}>
  {t().actions.edit}
</button>
<button
  aria-label={t().actions.of(t().actions.delete, name)}
  onclick={ondelete}
>
  {t().actions.delete}
</button>
