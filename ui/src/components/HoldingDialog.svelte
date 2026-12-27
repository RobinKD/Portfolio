<script lang="ts">
  import type { Currency, Holding } from "../lib/api";
  import { formatHeld } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { accountName, assetName, errorText, t } from "../lib/state.svelte";
  import Evolution from "./Evolution.svelte";
  import Figures from "./Figures.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    holding: Holding;
    currency: Currency;
    onsell: () => void;
    onclose: () => void;
  }

  let { holding, currency, onsell, onclose }: Props = $props();
</script>

<FormDialog
  title="{assetName(holding.asset)}, {accountName(holding.account)}"
  cancelLabel={t().actions.close}
  submitLabel={holding.quantity === "0" ? null : t().overview.sellAll}
  submit={onsell}
  {onclose}
>
  {#if "performance" in holding.outcome}
    <Figures
      performance={holding.outcome.performance}
      quantity={holding.quantity}
      {currency}
    />
  {:else}
    <p>
      {t().withUnit(
        t().fields.quantity,
        formatHeld(holding.quantity, language()),
      )}
    </p>
    <p>{errorText(holding.outcome.error)}</p>
  {/if}
  <Evolution
    holding={{ account: holding.account, asset: holding.asset }}
    {currency}
    version={holding}
  />
</FormDialog>
