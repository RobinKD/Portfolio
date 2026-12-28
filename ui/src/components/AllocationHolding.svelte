<script lang="ts">
  import { api, type Holding } from "../lib/api";
  import { latest } from "../lib/latest.svelte";
  import { settings } from "../lib/settings.svelte";
  import { accountName, assetName, t } from "../lib/state.svelte";
  import { afterUpdates } from "../lib/update.svelte";
  import FormDialog from "./FormDialog.svelte";
  import HoldingDialog from "./HoldingDialog.svelte";
  import TransactionForm from "./TransactionForm.svelte";

  /** The details of an asset, like in the overview, after a choice if several accounts hold it. */
  interface Props {
    asset: string;
    accounts: string[];
    /** Called after something changed, to refresh what is on screen, this included. */
    onchanged: () => void;
    onclose: () => void;
  }

  let { asset, accounts, onchanged, onclose }: Props = $props();

  let chosen = $state<string | null>(null);
  const account = $derived(
    chosen ?? (accounts.length === 1 ? (accounts[0] ?? null) : null),
  );
  let sale = $state.raw<(Holding & { quantity: string; date: string }) | null>(
    null,
  );
  const result = $derived(load());
  const loaded = latest(() => result);
  const current = $derived(
    loaded.value?.holdings.find(
      (holding) => holding.account === account && holding.asset === asset,
    ) ?? null,
  );

  function load() {
    afterUpdates();
    const { period: kind, start, end } = settings;
    return api.overview({ kind, start, end }, settings.currency);
  }

  function sell() {
    const quantity = current?.quantity;
    if (current && quantity && loaded.value)
      sale = { ...current, quantity, date: loaded.value.end };
  }
</script>

{#if sale}
  <TransactionForm
    transaction={null}
    {sale}
    onclose={() => {
      onchanged();
      onclose();
    }}
  />
{:else if account !== null}
  <HoldingDialog
    holding={{ account, asset }}
    {current}
    {loaded}
    version={result}
    currency={settings.currency}
    onsell={sell}
    oncorrected={onchanged}
    {onclose}
  />
{:else}
  <FormDialog
    title={t().allocation.chooseAccount(assetName(asset))}
    cancelLabel={t().actions.close}
    submitLabel={null}
    menu
    submit={() => undefined}
    {onclose}
  >
    <ul class="results sections">
      {#each accounts as id (id)}
        <li>
          <button type="button" onclick={() => (chosen = id)}>
            {accountName(id)}
          </button>
        </li>
      {/each}
    </ul>
  </FormDialog>
{/if}
