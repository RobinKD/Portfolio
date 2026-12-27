<script lang="ts">
  import { reload, t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    title: string;
    text: string;
    remove: () => Promise<unknown>;
    onclose: () => void;
  }

  let { title, text, remove, onclose }: Props = $props();

  async function submit() {
    await remove();
    await reload();
    onclose();
  }
</script>

<FormDialog {title} submitLabel={t().actions.delete} danger {submit} {onclose}>
  <p>{text}</p>
</FormDialog>
