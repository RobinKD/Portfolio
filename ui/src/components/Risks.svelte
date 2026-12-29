<script lang="ts">
  import { tick } from "svelte";

  import { api } from "../lib/api";
  import type { AppError, MissingData } from "../lib/errors";
  import { formatQuantity, formatShare, isolated } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { firstOf, oldPriceNotes, oldRateNotes } from "../lib/notes";
  import {
    type RiskFinding,
    type RiskGap,
    riskEntries,
    risks,
    saveRisks,
    showExampleExpenses,
  } from "../lib/risks.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import {
    accountName,
    assetName,
    assetsToEnter,
    chosenAccount,
    dateText,
    errorText,
    t,
    titleOf,
  } from "../lib/state.svelte";
  import { afterUpdates, refreshSections } from "../lib/update.svelte";
  import Icon from "./Icon.svelte";
  import Missing from "./Missing.svelte";
  import RiskSettings from "./RiskSettings.svelte";

  const texts = $derived(t().risks);
  const account = $derived(chosenAccount());
  let isEditing = $state(false);
  let leaveOut = $state<HTMLElement>();
  let choice = $state("");
  let opener = $state<HTMLElement>();

  api.appInfo().then(
    ({ demo }) => {
      if (demo) showExampleExpenses();
    },
    () => undefined,
  );

  const result = $derived(load());
  const loaded = latest(() => result);
  const found = $derived(loaded.value);
  const shown = $derived(
    found?.findings.filter(({ outcome }) => outcome.state !== "off") ?? [],
  );
  const off = $derived(
    found?.findings.filter(({ outcome }) => outcome.state === "off") ?? [],
  );

  /** Every reason why something has no value. */
  const problems = $derived([
    ...(found?.problems ?? []),
    ...shown.flatMap(({ outcome }) =>
      outcome.state === "unknown" && outcome.error ? [outcome.error] : [],
    ),
  ]);
  const missing = $derived.by(() => {
    const byText: Record<string, MissingData> = {};
    for (const error of problems)
      if (error.code === "missing_data")
        for (const item of error.missing) byText[JSON.stringify(item)] = item;
    return Object.values(byText);
  });
  const errors = $derived([
    ...new Set(
      problems.filter(({ code }) => code !== "missing_data").map(errorText),
    ),
  ]);
  const notes = $derived(
    found && shown.length > 0
      ? [
          ...(found.uncertain ? [t().overview.uncertain] : []),
          ...oldPriceNotes(found.old),
          ...(found.oldOpening.length > 0
            ? [
                texts.oldOpening(
                  firstOf(
                    found.oldOpening.map(({ asset, date }) =>
                      t().withUnit(isolated(assetName(asset)), dateText(date)),
                    ),
                  ),
                ),
              ]
            : []),
          ...oldRateNotes(found.oldRates),
          ...(found.estimated ? [t().cash.estimated] : []),
        ]
      : [],
  );

  const excluded = $derived(
    risks.excluded.filter((id) => assetName(id) !== "?"),
  );
  const choices = $derived([
    { value: "", label: texts.chooseAsset },
    ...assetsToEnter()
      .filter(({ id }) => !risks.excluded.includes(id))
      .map(({ id, name }) => ({ value: id, label: name })),
  ]);

  function load() {
    afterUpdates();
    const scope = account ? { account } : {};
    return api.risks(scope, settings.currency, riskEntries());
  }

  /** An error other than missing data tells more than the reason. */
  const reasonText = ({
    reason,
    error,
  }: {
    reason: RiskGap;
    error: AppError | null;
  }) =>
    error && error.code !== "missing_data"
      ? errorText(error)
      : texts.gaps[reason];

  const amount = ({ check }: RiskFinding, value: string) =>
    check === "reserve"
      ? texts.months(formatQuantity(value, language()))
      : formatShare(value, language());

  async function closeSettings() {
    isEditing = false;
    // Once the dialog has given the focus back: the button that asks for the expenses goes away
    // when they are known.
    await tick();
    if (risks.expenses[settings.currency])
      opener?.focus({ preventScroll: true });
  }

  function exclude() {
    if (choice) saveRisks({ excluded: [...risks.excluded, choice] });
    choice = "";
  }

  function include(id: string) {
    saveRisks({ excluded: risks.excluded.filter((one) => one !== id) });
    // The button is gone.
    leaveOut?.querySelector("select")?.focus();
  }
</script>

<section aria-labelledby="risks-title">
  <header class="wrap">
    <h2 id="risks-title">{titleOf(texts.title, account)}</h2>
    {#if found}
      <button bind:this={opener} onclick={() => (isEditing = true)}>
        {texts.settings}
      </button>
    {/if}
  </header>
  <p class="hint spaced">{texts.explained}</p>
  <Missing {missing} onsaved={refreshSections} />
  {#each errors.slice(0, 5) as error (error)}
    <p class="error spaced">{error}</p>
  {/each}
  {#if loaded.failure}
    <p class="error" role="alert">{errorText(loaded.failure.error)}</p>
  {:else if !found}
    <p class="empty">{t().loading}</p>
  {:else}
    <div class={{ waiting: !loaded.isCurrent }}>
      {#each notes as note (note)}<p class="hint named">{note}</p>{/each}
      {#if shown.length === 0}<p class="empty">{texts.allOff}</p>{/if}
      <ul class="risks">
        {#each shown as finding (finding.check)}
          <li>{@render line(finding)}</li>
        {/each}
      </ul>
      {#if off.length > 0 && shown.length > 0}
        <p class="hint">
          {texts.off(off.map(({ check }) => t().fields[check]).join(", "))}
        </p>
      {/if}
    </div>
  {/if}
</section>

{#if isEditing && found}
  <RiskSettings findings={found.findings} onclose={closeSettings} />
{/if}

{#snippet line(finding: RiskFinding)}
  {const { check, outcome, limit, minimum, assets, accounts } =
    $derived(finding)}
  <h3>{t().fields[check]}</h3>
  {#if outcome.state === "measured"}
    <p class={["state", { crossed: !outcome.respected }]}>
      <Icon name={outcome.respected ? "check" : "warning"} />
      <span>{(minimum ? texts.minimumSides : texts.sides)[outcome.side]}</span>
    </p>
    <p>
      <strong>{amount(finding, outcome.value)}</strong>
      <span>{texts.limit(amount(finding, limit), minimum)}</span>
    </p>
  {:else if outcome.state === "unknown"}
    <p class="state">
      <Icon name="unknown" /> <span>{texts.unknown}</span>
    </p>
    <p>{texts.reason(reasonText(outcome))}</p>
    {#if outcome.reason === "no_expenses"}
      <button onclick={() => (isEditing = true)}>{texts.enterExpenses}</button>
    {/if}
  {/if}
  {#if assets.length > 0}
    <p>{texts.assets(firstOf(assets.map((id) => isolated(assetName(id)))))}</p>
  {/if}
  {#if accounts.length > 0}
    <p>
      {texts.accounts(firstOf(accounts.map((id) => isolated(accountName(id)))))}
    </p>
  {/if}
  <p class="hint">{texts.meanings[check]}</p>
  {#if check === "largest_asset"}
    <details bind:this={leaveOut}>
      <summary>{texts.excluded(excluded.length)}</summary>
      <label>
        {texts.exclude}
        <!-- With the arrow keys, each asset on the way counts as a change of the list. -->
        <select bind:value={choice}>
          {#each choices as { value, label } (value)}
            <option {value}>{label}</option>
          {/each}
        </select>
      </label>
      <button onclick={exclude}>{texts.leaveOut}</button>
      <p class="hint">{texts.excludeHint}</p>
      {#each excluded as id (id)}
        <button
          onclick={() => {
            include(id);
          }}
        >
          {texts.include(isolated(assetName(id)))}
        </button>
      {/each}
    </details>
  {/if}
{/snippet}
