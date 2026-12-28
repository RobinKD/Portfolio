<script lang="ts">
  import { api, type PairedDevice } from "../lib/api";
  import { errorText, t, timeText } from "../lib/state.svelte";
  import { startSync, sync } from "../lib/sync.svelte";
  import DeleteDialog from "./DeleteDialog.svelte";
  import DeviceNameForm from "./DeviceNameForm.svelte";
  import PairDialog from "./PairDialog.svelte";
  import RowActions from "./RowActions.svelte";

  interface Props {
    demo: boolean;
  }

  let { demo }: Props = $props();

  let pairing = $state(false);
  let renaming = $state.raw<PairedDevice | null>(null);
  let forgetting = $state.raw<PairedDevice | null>(null);

  const texts = $derived(t().sync);
  const devices = $derived(sync.state?.devices ?? []);
</script>

<section aria-labelledby="sync-title">
  <h2 id="sync-title">{texts.title}</h2>
  {#if demo}
    <p>{texts.demo}</p>
  {:else}
    <p>{texts.hint}</p>
    {#if devices.length > 0}
      <table>
        <thead>
          <tr>
            <th scope="col">{texts.device}</th>
            <th scope="col">{texts.last}</th>
            <td></td>
          </tr>
        </thead>
        <tbody>
          {#each devices as device (device.id)}
            <tr>
              <th scope="row">{device.name}</th>
              <td data-label={texts.last}>
                {device.synchronised
                  ? timeText(device.synchronised)
                  : texts.never}
              </td>
              <td class="row-actions">
                <button
                  class="primary"
                  aria-label={texts.with(device.name)}
                  disabled={sync.state?.activity !== null}
                  onclick={() => startSync(device.id)}
                >
                  {texts.start}
                </button>
                <RowActions
                  name={device.name}
                  onedit={() => (renaming = device)}
                  ondelete={() => (forgetting = device)}
                  deleteLabel={texts.forgetLabel}
                />
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="hint">{texts.keepOpen}</p>
      {#if sync.state?.unreachable}
        <p class="error">
          {texts.unreachable}
          {errorText(sync.state.unreachable)}
        </p>
      {/if}
    {/if}
    <div class="actions start">
      <button
        class={{ primary: devices.length === 0 }}
        onclick={() => (pairing = true)}
      >
        {texts.pair}
      </button>
    </div>
  {/if}
</section>

{#if pairing}
  <PairDialog onclose={() => (pairing = false)} />
{:else if renaming}
  <DeviceNameForm device={renaming} onclose={() => (renaming = null)} />
{:else if forgetting}
  {const { id, name } = $derived(forgetting)}
  <DeleteDialog
    title={texts.forget}
    label={texts.forgetLabel}
    text={texts.forgetText(name)}
    remove={() => api.forgetDevice(id)}
    onclose={() => (forgetting = null)}
  />
{/if}
