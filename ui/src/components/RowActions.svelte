<script lang="ts">
  import { t } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  interface Props {
    /** Name of the row, for screen readers. */
    name: string;
    onedit: () => void;
    ondelete: () => void;
    deleteLabel?: string;
  }

  let { name, onedit, ondelete, deleteLabel }: Props = $props();

  const deleting = $derived(deleteLabel ?? t().actions.delete);
</script>

<!-- A narrow screen shows the icons, a wide one the texts. -->
<button aria-label={t().actions.of(t().actions.edit, name)} onclick={onedit}>
  <Icon name="edit" /><span>{t().actions.edit}</span>
</button>
<button aria-label={t().actions.of(deleting, name)} onclick={ondelete}>
  <Icon name="delete" /><span>{deleting}</span>
</button>
