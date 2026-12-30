<script lang="ts">
  import { tick } from "svelte";

  import type { Holding, Overview } from "../lib/api";
  import {
    formatHeld,
    formatMoney,
    formatUnitCost,
    isSome,
  } from "../lib/format";
  import {
    assetRows,
    detailNotes,
    gainName,
    gainText,
    holdingRow,
    isHeld,
    sorted,
    unitsOf,
  } from "../lib/holdings";
  import type { Latest } from "../lib/latest.svelte";
  import {
    language,
    otherGains,
    settings,
    switchGains,
  } from "../lib/settings.svelte";
  import { chosenAccount, errorText, t } from "../lib/state.svelte";
  import { otherCurrency, switchCurrency } from "../lib/update.svelte";
  import Figures from "./Figures.svelte";
  import Gain from "./Gain.svelte";
  import HoldingDetails from "./HoldingDetails.svelte";
  import HoldingRows from "./HoldingRows.svelte";
  import Icon from "./Icon.svelte";
  import Periods from "./Periods.svelte";

  /** What the user has of an asset: the main figures, then all of them, account by account. */
  interface Props {
    asset: string;
    /** That of the shown account, if one is chosen. */
    overview: Overview | null;
    loaded: Latest<unknown>;
    /** The evolution is computed again when this is another object. */
    version: unknown;
    /** Whether the asset was ever bought or sold in what is shown. */
    isTraded: boolean;
    onsell: (holding: Holding) => void;
    /** Called when the sales of a holding were corrected here. */
    oncorrected: () => void;
  }

  let {
    asset,
    overview,
    loaded,
    version,
    isTraded,
    onsell,
    oncorrected,
  }: Props = $props();

  const texts = $derived(t().overview);
  const currency = $derived(settings.currency);
  const holdings = $derived(
    overview?.holdings.filter((holding) => holding.asset === asset) ?? [],
  );
  const only = $derived(holdings.length === 1 ? holdings[0] : undefined);
  const total = $derived(
    only ? undefined : overview?.assets.find((total) => total.asset === asset),
  );
  const row = $derived(
    overview && assetRows(overview).find((row) => row.asset === asset),
  );
  const outcome = $derived((only ?? total)?.outcome);
  const performance = $derived(
    outcome && "performance" in outcome ? outcome.performance : null,
  );
  const units = $derived(total ? unitsOf(total) : only);
  const accounts = $derived(
    sorted(
      holdings.map((holding) => ({
        ...holdingRow(holding, overview as Overview, true),
        holding,
      })),
    ),
  );
  const notes = $derived([
    ...new Set([
      ...(only && overview ? detailNotes(only, overview) : []),
      ...(row?.notes ?? []),
    ]),
  ]);

  /** The account whose details are open, which stay so whatever the period. */
  let chosen = $state("");
  const subject = $derived(only?.account ?? (chosenAccount() || chosen));
  const current = $derived(
    holdings.find(({ account }) => account === subject) ?? null,
  );
  /** Until the user chooses: what is wrong, and how to correct it, is not to be looked for. */
  let wanted = $state<boolean | null>(null);
  const isOpen = $derived(
    wanted ?? (only !== undefined && "error" in only.outcome),
  );
  const hasDetails = $derived(
    holdings.length > 0 || (isOpen && isTraded && subject !== ""),
  );

  const shownAs = $derived(settings.gains || "percent");
  const money = (value: string) => formatMoney(value, currency, language());
  const cost = (value: string | null) =>
    value === null ? "–" : formatUnitCost(value, currency, language());

  function toggle(open: boolean) {
    wanted = open;
    if (only) chosen = only.account;
  }

  let details = $state<HTMLElement>();
  async function choose(holding: Holding) {
    chosen = holding.account;
    await tick();
    details?.focus();
  }
</script>

{#snippet amount(label: string, text: string, to: string, onswitch: () => void)}
  <div>
    <dt>{label}</dt>
    <dd>
      <button
        type="button"
        aria-label={texts.switches(t().actions.of(label, text), to)}
        onclick={onswitch}
      >
        <Gain {text} />
        <Icon name="transactions" />
      </button>
    </dd>
  </div>
{/snippet}
{#snippet figure(label: string, text: string)}
  <div>
    <dt>{label}</dt>
    <dd>{text}</dd>
  </div>
{/snippet}

<section aria-labelledby="held-title" class="held">
  <header>
    <h2 id="held-title">{t().assetPage.held}</h2>
    {#if only && isHeld(only)}
      <button
        type="button"
        onclick={() => {
          onsell(only);
        }}
      >
        {only.short ? texts.buyBackAll : texts.sellAll}
      </button>
    {/if}
  </header>
  <div class={{ waiting: overview && !loaded.isCurrent }}>
    {#if row}
      <p class="hint">
        {row.detail}
        {#if row.badge}<span class="badge">{row.badge}</span>{/if}
      </p>
    {/if}
    {#if performance}
      <dl class="figures">
        {@render amount(
          units?.short ? texts.countedValue : texts.marketValue,
          money(performance.marketValue),
          texts.inCurrency[otherCurrency()],
          switchCurrency,
        )}
        {@render amount(
          gainName(performance, shownAs),
          gainText(performance, shownAs, currency),
          texts.gainsAs[otherGains()],
          switchGains,
        )}
        {#if units?.quantity && units.short}
          {@render figure(
            texts.toBuyBack,
            formatHeld(units.quantity, language()),
          )}
          {@render figure(
            texts.averageSalePrice,
            cost(performance.short.averagePrice),
          )}
        {:else if units?.quantity}
          {@render figure(
            t().fields.quantity,
            formatHeld(units.quantity, language()),
          )}
          {#if isSome(units.quantity)}
            {@render figure(
              texts.averageUnitCost,
              cost(performance.averageUnitCost),
            )}
          {/if}
        {/if}
      </dl>
    {/if}
    {#each notes as note (note)}<p class="hint">{note}</p>{/each}
    {#if holdings.length === 0 && !hasDetails}
      {#if loaded.failure}
        <p class="error" role="alert">{errorText(loaded.failure.error)}</p>
      {:else}
        <p class="hint">
          {!overview
            ? t().loading
            : isTraded
              ? texts.empty
              : t().assetPage.never}
        </p>
      {/if}
      {#if loaded.failure || (overview && isTraded)}
        <Periods of={t().assetPage.held} />
      {/if}
    {/if}
  </div>
  {#if hasDetails}
    <details class="rest" bind:open={() => isOpen, toggle}>
      <summary>
        {accounts.length > 1 ? t().assetPage.byAccount : texts.allFigures}
      </summary>
      {#if isOpen}
        {#if accounts.length > 1}
          {#if total && performance}
            <h3>{t().worth.total}</h3>
            <Figures {performance} {currency} {...unitsOf(total)} />
          {/if}
          <h3>{texts.byAccount}</h3>
          <p class="hint">{texts.inAccounts}</p>
          <HoldingRows
            label={texts.byAccount}
            rows={accounts}
            {currency}
            asTable={false}
            onopen={({ holding }: { holding: Holding }) => choose(holding)}
          />
        {/if}
        {#if subject}
          <div tabindex="-1" bind:this={details}>
            <HoldingDetails
              holding={{ account: subject, asset }}
              {current}
              {loaded}
              {version}
              {currency}
              notes={current && overview && !only
                ? detailNotes(current, overview)
                : []}
              isOneOfSeveral={!only}
              {onsell}
              {oncorrected}
            />
          </div>
        {/if}
      {/if}
    </details>
  {/if}
</section>
