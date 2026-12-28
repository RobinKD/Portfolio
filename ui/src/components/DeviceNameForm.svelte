<script lang="ts">
  import { untrack } from "svelte";

  import { api, type PairedDevice } from "../lib/api";
  import { t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    device: PairedDevice;
    onclose: () => void;
  }

  let { device, onclose }: Props = $props();

  let name = $state(untrack(() => device.name));

  async function submit() {
    await api.renameDevice(device.id, name);
    onclose();
  }
</script>

<FormDialog title={t().sync.rename} {submit} {onclose}>
  <label>
    {t().fields.name}
    <input bind:value={name} maxlength="40" />
  </label>
</FormDialog>
