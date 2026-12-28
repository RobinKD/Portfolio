<script lang="ts">
  import type { Currency, Holding } from "../lib/api";
  import type { Latest } from "../lib/latest.svelte";
  import { formatHeld } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { accountName, assetName, errorText, t } from "../lib/state.svelte";
  import Evolution from "./Evolution.svelte";
  import Figures from "./Figures.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    /** What the user opened. */
    holding: Holding;
    /** The same with the results of the chosen period, or `null` if it was not held then. */
    current: Holding | null;
    /** The overview these results come from. */
    loaded: Latest<unknown>;
    /** The evolution is computed again when this is another object. */
    version: unknown;
    currency: Currency;
    onsell: () => void;
    onclose: () => void;
  }

  let { holding, current, loaded, version, currency, onsell, onclose }: Props =
    $props();

  // An error is about the chosen period: the user can choose another one here.
  const instead = $derived.by(() => {
    if (loaded.failure) return errorText(loaded.failure.error);
    return current ? null : t().overview.empty;
  });
</script>

<FormDialog
  title="{assetName(holding.asset)}, {accountName(holding.account)}"
  cancelLabel={t().actions.close}
  submitLabel={!current?.quantity || current.quantity === "0"
    ? null
    : t().overview.sellAll}
  submit={onsell}
  informative
  {onclose}
>
  {#if current}
    <div class={{ waiting: !loaded.isCurrent }}>
      {#if "performance" in current.outcome}
        <Figures
          performance={current.outcome.performance}
          quantity={current.quantity ?? undefined}
          {currency}
        />
      {:else}
        {#if current.quantity !== null}
          <p>
            {t().withUnit(
              t().fields.quantity,
              formatHeld(current.quantity, language()),
            )}
          </p>
        {/if}
        <p>{errorText(current.outcome.error)}</p>
      {/if}
    </div>
  {/if}
  <Evolution
    holding={{ account: holding.account, asset: holding.asset }}
    {currency}
    {version}
    {instead}
  />
</FormDialog>
