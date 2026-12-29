<script lang="ts">
  import { t } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  interface Props {
    /** Name of the row, for screen readers. */
    name: string;
    onedit: () => void;
    ondelete: () => void;
    editLabel?: string;
    deleteLabel?: string;
  }

  let { name, onedit, ondelete, editLabel, deleteLabel }: Props = $props();

  const editing = $derived(editLabel ?? t().actions.edit);
  const deleting = $derived(deleteLabel ?? t().actions.delete);
</script>

<!-- A narrow screen shows the icons, a wide one the texts. -->
<button aria-label={t().actions.of(editing, name)} onclick={onedit}>
  <Icon name="edit" /><span>{editing}</span>
</button>
<button aria-label={t().actions.of(deleting, name)} onclick={ondelete}>
  <Icon name="delete" /><span>{deleting}</span>
</button>
