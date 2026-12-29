<script lang="ts">
  import { api } from "../lib/api";
  import type { MissingData } from "../lib/errors";
  import { formatGain, formatPercent, isolate, isSome } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import {
    firstOf,
    netGainName,
    oldPriceNotes,
    oldRateNotes,
    openingNotes,
    returnName,
  } from "../lib/notes";
  import {
    type Ranked,
    RANKING_ORDERS,
    type RankingOrder,
  } from "../lib/ranking";
  import { language, settings } from "../lib/settings.svelte";
  import {
    assetName,
    chosenAccount,
    dateText,
    errorText,
    t,
    titleOf,
  } from "../lib/state.svelte";
  import { afterUpdates, refreshSections } from "../lib/update.svelte";
  import Choice from "./Choice.svelte";
  import Gain from "./Gain.svelte";
  import Missing from "./Missing.svelte";
  import Periods from "./Periods.svelte";

  /** The assets that helped and hurt the most over the shared period. */

  const texts = $derived(t().ranking);
  const account = $derived(chosenAccount());
  let order = $state<RankingOrder>("byGain");
  const result = $derived(load());
  const loaded = latest(() => result);
  const found = $derived(loaded.value);

  const gain = (value: string) =>
    formatGain(value, settings.currency, language());
  /** A name of any direction, in a sentence. */
  const isolated = (asset: string) => isolate(assetName(asset));

  const missing = $derived.by(() => {
    const byText: Record<string, MissingData> = {};
    for (const { error } of found?.leftOut ?? [])
      if (error.code === "missing_data")
        for (const item of error.missing) byText[JSON.stringify(item)] = item;
    return Object.values(byText);
  });
  /** What has no result, each with its reason. Two assets can have the same name. */
  const problems = $derived([
    ...new Set(
      (found?.leftOut ?? []).map(({ asset, error }) =>
        t().actions.of(
          asset === null ? texts.interest : isolated(asset),
          error.code === "missing_data"
            ? t().overview.incomplete
            : errorText(error),
        ),
      ),
    ),
  ]);
  const notes = $derived.by(() => {
    if (!found) return [];
    const { others } = found[order];
    const without = found.withoutReturn.map(({ asset }) => isolated(asset));
    return [
      ...(others.length > 0
        ? [texts.others(others.length, firstOf(others.map(isolated)))]
        : []),
      ...(without.length > 0 ? [texts.withoutReturn(firstOf(without))] : []),
      ...(found.uncertain ? [t().overview.uncertain] : []),
      ...oldPriceNotes(found.old),
      ...openingNotes(found.oldOpening, true),
      ...oldRateNotes(found.oldRates),
    ];
  });
  /** What leads from the assets to the net gain of the overview. */
  const sums = $derived.by(() => {
    if (!found) return [];
    const { count, assetsGain, interest, netGain } = found;
    const parts = [
      { name: texts.sum(count), value: assetsGain },
      ...(interest !== null && isSome(interest)
        ? [{ name: texts.interest, value: interest }]
        : []),
    ];
    return [...parts, { name: netGainName(), value: netGain }];
  });

  function load() {
    afterUpdates();
    const { period: kind, start, end, currency } = settings;
    return api.ranking(
      account ? { account } : {},
      { kind, start, end },
      currency,
    );
  }
</script>

<section aria-labelledby="ranking-title">
  <header>
    <h2 id="ranking-title">{titleOf(texts.title, account)}</h2>
  </header>
  <Periods of={texts.title} />
  <p class="hint spaced">{texts.sharedPeriod}</p>
  <div class="filters">
    <Choice
      label={texts.order}
      bind:value={order}
      options={RANKING_ORDERS.map((value) => ({
        value,
        label: texts.orders[value],
      }))}
    />
  </div>
  <Missing {missing} onsaved={refreshSections} />
  {#if loaded.failure}
    <p class="error" role="alert">{errorText(loaded.failure.error)}</p>
  {:else if !found}
    <p class="empty">{t().loading}</p>
  {:else}
    <div class={{ waiting: !loaded.isCurrent }}>
      <p class="hint">
        {t().overview.range(dateText(found.start), dateText(found.end))}
      </p>
      {#if problems.length > 0}
        <p class="hint">{texts.leftOut}</p>
        <ul class="hint named">
          {#each problems as problem (problem)}<li>{problem}</li>{/each}
        </ul>
      {/if}
      {#if found.count === 0}
        {#if problems.length === 0}<p class="empty">{texts.empty}</p>{/if}
      {:else}
        <div class="allocation ranking">
          {@render list(texts.best, found[order].best, texts.noBest[order])}
          {@render list(texts.worst, found[order].worst, texts.noWorst[order])}
          <div>
            {#each notes as note (note)}
              <p class="hint named">{note}</p>
            {/each}
            <dl class="summary">
              {#each sums as { name, value } (name)}
                <div>
                  <dt>{name}</dt>
                  <dd>
                    {#if value === null}
                      {t().overview.incomplete}
                    {:else}
                      <Gain text={gain(value)} />
                    {/if}
                  </dd>
                </div>
              {/each}
            </dl>
          </div>
        </div>
      {/if}
    </div>
  {/if}
</section>

{#snippet list(title: string, ranked: Ranked[], none: string)}
  <div>
    <h3>{title}</h3>
    {#if ranked.length === 0}
      <p class="hint">{none}</p>
    {:else}
      <table aria-label={title}>
        <thead>
          <tr>
            <th scope="col">{t().fields.asset}</th>
            <th scope="col" class="number">{netGainName()}</th>
            <th scope="col" class="number">{returnName()}</th>
          </tr>
        </thead>
        <tbody>
          {#each ranked as { asset, short, netGain, returnPercent } (asset)}
            <tr>
              <th scope="row">
                <bdi>{assetName(asset)}</bdi>
                {#if short}<span class="badge">{texts.short}</span>{/if}
              </th>
              <td class="number" data-label={netGainName()}>
                <Gain text={gain(netGain)} />
              </td>
              <td class="number" data-label={returnName()}>
                <Gain
                  text={returnPercent === null
                    ? "–"
                    : formatPercent(returnPercent, language())}
                />
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
{/snippet}
