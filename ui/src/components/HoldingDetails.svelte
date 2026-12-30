<script lang="ts">
  import {
    api,
    type BlockedSale,
    type Change,
    type Currency,
    type GainParts,
    type Holding,
  } from "../lib/api";
  import { correctionOf, isHeldAndShort } from "../lib/blocked";
  import type { AppError } from "../lib/errors";
  import { isHeld, whyNot } from "../lib/holdings";
  import type { Latest } from "../lib/latest.svelte";
  import { formatGain, formatHeld } from "../lib/format";
  import { oldRateNotes } from "../lib/notes";
  import { language } from "../lib/settings.svelte";
  import {
    accountName,
    assetName,
    dateText,
    entities,
    errorText,
    reload,
    t,
  } from "../lib/state.svelte";
  import Evolution from "./Evolution.svelte";
  import Figures from "./Figures.svelte";
  import Gain from "./Gain.svelte";
  import SalesDialog from "./SalesDialog.svelte";

  interface Props {
    /** What the user opened. */
    holding: Pick<Holding, "account" | "asset">;
    /** The same with the results of the chosen period, or `null` if it was not held then. */
    current: Holding | null;
    /** The overview these results come from. */
    loaded: Latest<unknown>;
    /** The evolution is computed again when this is another object. */
    version: unknown;
    currency: Currency;
    /** What to know about its result, such as the day of its price. */
    notes?: string[];
    /** Whether others are on the page, and what this one is called then. */
    isOneOfSeveral?: boolean;
    /** Sells or buys back everything. */
    onsell: (holding: Holding) => void;
    /** Called when the sales of the holding were corrected here. */
    oncorrected: () => void;
  }

  let {
    holding,
    current,
    loaded,
    version,
    currency,
    notes = [],
    isOneOfSeveral = false,
    onsell,
    oncorrected,
  }: Props = $props();

  // An error is about the chosen period: the user can choose another one here.
  const instead = $derived.by(() => {
    if (loaded.failure) return errorText(loaded.failure.error);
    if (current) return null;
    return loaded.value ? t().overview.empty : t().loading;
  });

  const texts = $derived(t().overview);
  const name = $derived(
    `${assetName(holding.asset)}, ${accountName(holding.account)}`,
  );
  const ownCurrency = $derived(
    entities.assets.find(({ id }) => id === holding.asset)?.currency ?? "",
  );
  const figures = ({ asset, exchangeRate }: Parts) => [
    { label: texts.assetPart, value: asset },
    { label: texts.ratePart, value: exchangeRate },
  ];
  type Parts = Extract<GainParts, { parts: unknown }>["parts"];

  /** Those of the gain, and those that only its parts need. */
  const oldRates = $derived.by(() => {
    if (!current || "error" in current.outcome) return [];
    const { parts, outcome } = current;
    const all = [
      ...outcome.performance.oldRates,
      ...(parts && "parts" in parts ? parts.parts.oldRates : []),
    ];
    const byDay = Object.fromEntries(all.map((old) => [old.on, old]));
    return oldRateNotes(
      Object.values(byDay).sort((a, b) => (a.on < b.on ? -1 : 1)),
    );
  });

  /** After a merge, the holding can sell more than it has, or buy back more than it owes. */
  const correction = $derived<Change>({
    kind: "correct",
    account: holding.account,
    asset: holding.asset,
  });
  const correctable = $derived(current && correctionOf(current));
  let excess = $state.raw<BlockedSale[] | null>(null);
  let failure = $state.raw<unknown>(null);

  async function correct() {
    failure = null;
    try {
      const { sales } = await api.blockers(correction, []);
      if (sales.length > 0) excess = sales;
      // Corrected elsewhere since these results were computed.
      else await corrected();
    } catch (error) {
      failure = error;
    }
  }

  async function corrected() {
    await reload();
    oncorrected();
    excess = null;
  }

  function whyWhole(error: AppError): string {
    if (error.code !== "missing_data") return errorText(error);
    const dates = error.missing.map(({ date }) => dateText(date));
    return texts.partsMissing(dates.join(", "));
  }
</script>

<section class="holding" aria-label={name}>
  {#if isOneOfSeveral}
    <header>
      <h3>{accountName(holding.account)}</h3>
      {#if current && isHeld(current)}
        <button
          type="button"
          onclick={() => {
            onsell(current);
          }}
        >
          {current.short ? texts.buyBackAll : texts.sellAll}
        </button>
      {/if}
    </header>
  {/if}
  {#if current}
    <div class={{ waiting: !loaded.isCurrent }}>
      {#if current.short}
        <p><span class="badge">{texts.short}</span></p>
      {/if}
      {#if "performance" in current.outcome}
        <Figures
          performance={current.outcome.performance}
          quantity={current.quantity ?? undefined}
          short={current.short}
          {currency}
        />
        {#if current.parts && "parts" in current.parts}
          <p class="hint">
            {current.short
              ? texts.shortParts(ownCurrency)
              : texts.parts(ownCurrency)}
          </p>
          <dl class="figures">
            {#each figures(current.parts.parts) as { label, value } (label)}
              <div>
                <dt>{label}</dt>
                <dd>
                  <Gain text={formatGain(value, currency, language())} />
                </dd>
              </div>
            {/each}
          </dl>
        {:else if current.parts}
          <p class="hint">{whyWhole(current.parts.error)}</p>
        {/if}
        {#each [...notes, ...oldRates] as note (note)}<p class="hint">
            {note}
          </p>{/each}
        {#if current.short}<p class="hint">{texts.shortHint}</p>{/if}
      {:else}
        {#if current.quantity !== null}
          <p>
            {t().withUnit(
              current.short ? texts.toBuyBack : t().fields.quantity,
              formatHeld(current.quantity, language()),
            )}
          </p>
        {/if}
        <p>{errorText(current.outcome.error)}</p>
        {#if current.outcome.error.code === "missing_data"}
          <p class="hint">{whyNot(current.outcome)}</p>
        {/if}
        {#if correctable}
          <button type="button" onclick={correct}>
            {correctable.correct}
          </button>
          {#if failure !== null}
            <p class="error" role="alert">{errorText(failure)}</p>
          {/if}
        {:else if isHeldAndShort(current.outcome.error)}
          <p>{texts.heldAndShort}</p>
        {/if}
      {/if}
    </div>
  {/if}
  <Evolution
    scope={{ account: holding.account, asset: holding.asset }}
    {currency}
    {version}
    periodsOf={name}
    {instead}
  />
</section>

{#if excess}
  <SalesDialog
    change={correction}
    sales={excess}
    onsaved={corrected}
    onclose={() => (excess = null)}
  />
{/if}
