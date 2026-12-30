<script lang="ts">
  import type { AssetTotal, Currency, Holding, Overview } from "../lib/api";
  import { isSome } from "../lib/format";
  import { type AssetRow, holdingRow, sorted } from "../lib/holdings";
  import { t } from "../lib/state.svelte";
  import Figures from "./Figures.svelte";
  import FormDialog from "./FormDialog.svelte";
  import HoldingRows from "./HoldingRows.svelte";

  /** An asset held in several accounts: its total, then the account to open. */
  interface Props {
    row: AssetRow;
    overview: Overview;
    currency: Currency;
    onchoose: (holding: Holding) => void;
    onclose: () => void;
  }

  let { row, overview, currency, onchoose, onclose }: Props = $props();

  const texts = $derived(t().overview);
  const total = $derived(
    overview.assets.find(({ asset }) => asset === row.asset),
  );
  const accounts = $derived(
    sorted(
      row.holdings.map((holding) => ({
        ...holdingRow(holding, overview, true),
        holding,
      })),
    ),
  );

  /** Units held and units owed do not add up: both are then only under the name. */
  function unitsOf({ held, owed }: AssetTotal) {
    if (held === null || owed === null) return {};
    if (!isSome(owed)) return { quantity: held };
    return isSome(held) ? {} : { quantity: owed, short: true };
  }
</script>

<FormDialog
  title={row.name}
  cancelLabel={t().actions.close}
  submitLabel={null}
  informative
  submit={() => undefined}
  {onclose}
>
  <p>{row.detail}</p>
  <h3>{texts.byAccount}</h3>
  <p class="hint">{texts.inAccounts}</p>
  <HoldingRows
    label={texts.byAccount}
    rows={accounts}
    {currency}
    asTable={false}
    onopen={({ holding }: { holding: Holding }) => {
      onchoose(holding);
    }}
  />
  {#if total && "performance" in total.outcome}
    <h3>{t().worth.total}</h3>
    <Figures
      performance={total.outcome.performance}
      {currency}
      {...unitsOf(total)}
    />
  {/if}
  {#each row.notes as note (note)}<p class="hint">{note}</p>{/each}
</FormDialog>
