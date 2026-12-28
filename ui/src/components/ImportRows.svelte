<script lang="ts">
  import {
    api,
    ASSET_KINDS,
    type AssetKind,
    CURRENCIES,
    type Currency,
    type ImportChoices,
    type ImportParty,
    type ImportPlan,
    type ImportTable,
    type Meaning,
    MEANINGS,
    ROW_STATUSES,
    type RowStatus,
  } from "../lib/api";
  import { isAppError } from "../lib/errors";
  import { remember } from "../lib/imports";
  import { latest } from "../lib/latest.svelte";
  import { entities, errorText, t } from "../lib/state.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";
  import ImportTableRows from "./ImportTableRows.svelte";
  import Pages from "./Pages.svelte";

  /** What an import would add, with what the file does not tell: the last step before it. */
  interface Props {
    /** `null` for an export in JSON. */
    table: ImportTable | null;
    choices: ImportChoices;
    onimported: (rows: number, newAssets: number) => Promise<void>;
    onclose: () => void;
  }

  let { table, choices = $bindable(), onimported, onclose }: Props = $props();

  let status = $state<RowStatus | "all">("all");

  /** One after the other: only the last plan made can be confirmed. */
  let queue: Promise<unknown> = Promise.resolve();
  function plan(wanted: ImportChoices): Promise<ImportPlan> {
    const planned = queue.then(() => api.planImport(wanted));
    queue = planned.catch(() => undefined);
    return planned;
  }
  const asked = $derived(plan($state.snapshot(choices)));
  const planned = latest(() => asked);

  const texts = $derived(t().exchange);
  const now = $derived(planned.value);
  const added = $derived(now?.counts.add ?? 0);
  const doubtful = $derived(now?.counts.doubtful ?? 0);
  const created = $derived(now ? now.newAccounts + now.newAssets : 0);
  const total = $derived(
    Object.values(now?.counts ?? {}).reduce((sum, count) => sum + count, 0),
  );
  // The chosen status can have lost its last row.
  const shown = $derived(
    status !== "all" && now?.counts[status] ? status : "all",
  );
  const submitLabel = $derived(
    added > 0 ? texts.run(added) : created > 0 ? texts.runNew : null,
  );
  /** An export of this application names its entries, even those deleted here since. */
  const isOurs = $derived(
    table === null || choices.columns.account_id !== undefined,
  );
  /** Whether the amount of a trade is what its price comes from. */
  const pricesTotals = $derived(
    choices.columns.amount !== undefined &&
      choices.columns.price === undefined &&
      choices.columns.fee !== undefined,
  );
  // Those without a meaning first: they need the user.
  const kinds = $derived(
    (now?.kinds ?? []).toSorted(
      (a, b) => Number(a.meaning !== null) - Number(b.meaning !== null),
    ),
  );

  /** With a first choice that chooses nothing. */
  function options<T extends string>(
    values: readonly T[],
    labels: Record<T, string>,
  ): { value: T | ""; label: string }[] {
    return [
      { value: "", label: texts.choose },
      ...values.map((value) => ({ value, label: labels[value] })),
    ];
  }
  const currencies = { EUR: "EUR", USD: "USD" };

  function targets(existing: { id: string; name: string }[]) {
    return [
      { value: "new", label: texts.targets.new },
      { value: "leave_out", label: texts.targets.leave_out },
      ...existing.map(({ id, name }) => ({ value: id, label: name })),
    ];
  }

  function chooseAccount(account: string) {
    choices.account = account === "new" || account === "" ? null : account;
    choices.accountName = account === "new" ? "" : null;
  }

  const nameOf = ({ name, symbol, isin, rows }: ImportParty) => {
    const code = symbol ?? isin;
    const full = code && code !== name ? `${name}, ${code}` : name;
    return texts.found(full, rows);
  };

  async function submit() {
    // What was confirmed is not what is on screen any more.
    if (!now || !planned.isCurrent) return;
    try {
      await api.runImport(now.id);
    } catch (error) {
      // Shows what would happen now.
      if (isAppError(error) && error.code === "outdated") {
        choices = { ...choices };
      }
      throw error;
    }
    if (table) remember(table, $state.snapshot(choices), now);
    await onimported(added, now.newAssets);
  }
</script>

<FormDialog
  title={texts.import}
  {submitLabel}
  cancelLabel={table ? t().actions.back : undefined}
  informative={table !== null}
  committed
  wide
  {submit}
  {onclose}
>
  {#if planned.failure}
    <p class="error" role="alert">{errorText(planned.failure.error)}</p>
  {/if}
  {#if now}
    {#if now.dates === "ambiguous"}
      <Choice
        label={texts.dates}
        bind:value={
          () => choices.dates ?? "", (order) => (choices.dates = order || null)
        }
        options={options(["day_first", "month_first"], texts.dateOrders)}
      />
    {/if}
    {#if now.numbers === "ambiguous"}
      <Choice
        label={texts.numbers}
        bind:value={
          () => choices.numbers ?? "",
          (sign) => (choices.numbers = sign || null)
        }
        options={options(["comma", "point"], texts.decimalSigns)}
      />
    {/if}
    {#if now.untold.includes("type")}
      <Choice
        label={texts.defaultKind}
        bind:value={
          () => choices.defaultKind ?? "",
          (kind) => (choices.defaultKind = kind || null)
        }
        options={options(MEANINGS, texts.meanings)}
      />
    {/if}
    {#if now.untold.includes("account")}
      <Choice
        label={texts.intoAccount}
        bind:value={
          () => choices.account ?? (choices.accountName === null ? "" : "new"),
          chooseAccount
        }
        options={[
          { value: "", label: texts.choose },
          { value: "new", label: texts.newAccount },
          ...entities.accounts.map(({ id, name }) => ({
            value: id,
            label: name,
          })),
        ]}
      />
      {#if choices.accountName !== null}
        <label>
          {texts.accountName}
          <input
            type="text"
            autocomplete="off"
            value={choices.accountName}
            onchange={(event) =>
              (choices.accountName = event.currentTarget.value)}
          />
        </label>
      {/if}
    {/if}
    {#if now.untold.includes("currency")}
      <Choice
        label={texts.defaultCurrency}
        bind:value={
          () => choices.currency ?? "",
          (currency: Currency | "") => (choices.currency = currency || null)
        }
        options={options(CURRENCIES, currencies)}
      />
    {/if}
    {#if now.untold.includes("asset_kind")}
      <Choice
        label={texts.assetKind}
        bind:value={
          () => choices.defaultAssetKind ?? "",
          (kind: AssetKind | "") => (choices.defaultAssetKind = kind || null)
        }
        options={options(ASSET_KINDS, t().assets.kinds)}
      />
    {/if}
    {#if pricesTotals}
      <Choice
        label={texts.totalWithFee}
        bind:value={
          () => (choices.totalWithFee ? "with" : "without"),
          (chosen) => (choices.totalWithFee = chosen === "with")
        }
        options={(["without", "with"] as const).map((value) => ({
          value,
          label: texts.totals[value],
        }))}
      />
    {/if}

    {#if table && kinds.length > 0}
      <details open={kinds[0]?.meaning === null}>
        <summary>{texts.kinds}</summary>
        <div class="grid">
          {#each kinds as { key, text, rows, meaning } (key)}
            <Choice
              label={texts.found(text, rows)}
              bind:value={
                () => meaning ?? "",
                (chosen: Meaning | "") => {
                  if (chosen) choices.kinds[key] = chosen;
                  else Reflect.deleteProperty(choices.kinds, key);
                }
              }
              options={options(MEANINGS, texts.meanings)}
            />
          {/each}
        </div>
      </details>
    {/if}
    {#if now.accounts.length > 0}
      <details>
        <summary>{texts.accounts} ({now.accounts.length})</summary>
        <Pages items={now.accounts} size={20}>
          {#snippet children(page: ImportParty[])}
            <div class="grid">
              {#each page as account (account.key)}
                <Choice
                  label={nameOf(account)}
                  bind:value={
                    () => account.target,
                    (target) => (choices.accounts[account.key] = target)
                  }
                  options={targets(entities.accounts)}
                />
              {/each}
            </div>
          {/snippet}
        </Pages>
      </details>
    {/if}
    {#if now.assets.length > 0}
      <details>
        <summary>{texts.assets} ({now.assets.length})</summary>
        <Pages items={now.assets} size={20}>
          {#snippet children(page: ImportParty[])}
            {#each page as asset (asset.key)}
              <div class="grid">
                <Choice
                  label={nameOf(asset)}
                  bind:value={
                    () => asset.target,
                    (target) => (choices.assets[asset.key] = target)
                  }
                  options={targets(entities.assets)}
                />
                {#if asset.target === "new"}
                  <Choice
                    label={texts.kindOf(asset.name)}
                    bind:value={
                      () => asset.kind ?? "",
                      (kind: AssetKind | "") => {
                        if (kind) choices.assetKinds[asset.key] = kind;
                        else
                          Reflect.deleteProperty(choices.assetKinds, asset.key);
                      }
                    }
                    options={options(ASSET_KINDS, t().assets.kinds)}
                  />
                {/if}
              </div>
            {/each}
          {/snippet}
        </Pages>
      </details>
    {/if}

    <h3>{texts.rows}</h3>
    <div role="status">
      {#if total > 0}
        <p>
          {ROW_STATUSES.filter((status) => now.counts[status])
            .map((status) =>
              texts.status(texts.statuses[status], now.counts[status] ?? 0),
            )
            .join(" · ")}
        </p>
      {/if}
      <p>{texts.creates(now.newAccounts, now.newAssets)}</p>
      {#if isOurs && submitLabel !== null}<p>{texts.deletedReturns}</p>{/if}
      <p class="hint">
        {submitLabel === null ? texts.nothing : texts.allOrNothing}
      </p>
    </div>
    {#if doubtful > 0 || choices.doubtful}
      <label class="check">
        <input type="checkbox" bind:checked={choices.doubtful} />
        {texts.addDoubtful}
      </label>
    {/if}
    {#if total > 0}
      <Choice
        label={texts.show}
        bind:value={() => shown, (chosen) => (status = chosen)}
        options={[
          { value: "all", label: texts.all(total) },
          ...ROW_STATUSES.filter((status) => now.counts[status]).map(
            (value) => ({
              value,
              label: texts.status(
                texts.statuses[value],
                now.counts[value] ?? 0,
              ),
            }),
          ),
        ]}
      />
      {#key shown}
        <ImportTableRows
          plan={now.id}
          status={shown === "all" ? null : shown}
          total={shown === "all" ? total : (now.counts[shown] ?? 0)}
          onchoose={(row: number, add: boolean) => {
            choices.rows[row] = add;
          }}
        />
      {/key}
    {/if}
  {/if}
</FormDialog>
