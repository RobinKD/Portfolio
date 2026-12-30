<script lang="ts">
  import { tick } from "svelte";
  import { MediaQuery } from "svelte/reactivity";

  import Calendar from "../components/Calendar.svelte";
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import IncomeForm from "../components/IncomeForm.svelte";
  import OperationFilters from "../components/OperationFilters.svelte";
  import OperationRows from "../components/OperationRows.svelte";
  import Pages from "../components/Pages.svelte";
  import RowActions from "../components/RowActions.svelte";
  import RowLabels from "../components/RowLabels.svelte";
  import SavedElsewhere from "../components/SavedElsewhere.svelte";
  import TransactionForm from "../components/TransactionForm.svelte";
  import { api, type Income, type Transaction } from "../lib/api";
  import {
    countByDay,
    formatDay,
    openingDay,
    OPERATIONS,
  } from "../lib/calendar";
  import type { Entry } from "../lib/entry";
  import { activeFilters, clearFilters, filters } from "../lib/filters.svelte";
  import {
    focusAdd,
    followOperations,
    rememberSaved,
    type Saved,
  } from "../lib/saved.svelte";
  import { searchable, searchedNames } from "../lib/searchable";
  import {
    formatPrice,
    formatQuantity,
    isSome,
    revealed,
    today,
  } from "../lib/format";
  import {
    language,
    saveSettings,
    settings,
    TRANSACTION_VIEWS,
  } from "../lib/settings.svelte";
  import {
    accountName,
    assetName,
    chooseAccount,
    chosenAccount,
    dateText,
    momentText,
    entities,
    hasShortSales,
    isCost,
    t,
  } from "../lib/state.svelte";

  /** The date is that of a new entry, today without one. */
  let editing = $state.raw<{
    transaction: Transaction | null;
    date?: string;
  } | null>(null);
  let editingIncome = $state.raw<{
    income: Income | null;
    date?: string;
  } | null>(null);
  let deleting = $state.raw<Entry | null>(null);
  let isDeleted = false;
  /** Where the table would become cards of labels. The style sheet has the same limits. */
  const isNarrow = new MediaQuery("(width < 79rem), (height < 30rem)");

  const account = $derived(chosenAccount());
  const isShown = (entry: Transaction | Income) =>
    account === "" || entry.account === account;
  const ready = $derived(
    entities.accounts.length > 0 && entities.assets.length > 0,
  );
  const trades = $derived(
    entities.transactions
      .filter(isShown)
      .map((transaction): Entry => ({ date: transaction.date, transaction })),
  );
  const incomes = $derived(
    entities.incomes
      .filter(isShown)
      .map((income): Entry => ({ date: income.date, income })),
  );
  // Both lists are sorted by date already, and those of one day keep their order.
  const all = $derived(
    [...trades, ...incomes]
      .sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0))
      .reverse(),
  );
  /** Only prepared once a search or a tag needs it: it takes a while for thousands of operations. */
  const looks = $derived.by(() => {
    const names = searchedNames();
    return new Map(
      all.map((entry) => [
        entry,
        entry.transaction
          ? searchable("transaction", entry.transaction, names)
          : searchable("income", entry.income, names),
      ]),
    );
  });
  const kindOf = ({ transaction, income }: Entry) =>
    (transaction ?? income).kind;
  const kinds = $derived.by(() => {
    const used = new Set(all.map(kindOf));
    return OPERATIONS.filter((kind) => used.has(kind));
  });
  const assets = $derived(
    new Set(
      all.map((entry) => (entry.transaction ?? entry.income).asset ?? ""),
    ),
  );
  const newestFirst = $derived.by(() => {
    const { words, asset, tags } = activeFilters();
    const { kind } = filters;
    const matches = (entry: Entry) => {
      const look = looks.get(entry);
      return (
        look !== undefined &&
        tags.every((tag) => look.tags.has(tag)) &&
        words.every((word) => look.text.includes(word))
      );
    };
    const isSearch = words.length + tags.length > 0;
    return all.filter(
      (entry) =>
        (kind === "all" ||
          (kind === "trades" && entry.transaction) ||
          (kind === "incomes" && entry.income) ||
          kindOf(entry) === kind) &&
        (!asset || (entry.transaction ?? entry.income).asset === asset.id) &&
        (!isSearch || matches(entry)),
    );
  });
  const counts = $derived(
    countByDay(
      newestFirst.map((entry) => {
        return { date: entry.date, operation: kindOf(entry) };
      }),
    ),
  );
  const opening = $derived(openingDay([...counts.keys()].sort(), today()));
  // Then the calendar stays where it is, whatever an update or a merge brings. Without any
  // operation yet, it opens on the first ones. Another account opens on its own.
  let chosen = $state.raw({ account: "", day: null as string | null });
  const chosenDay = $derived(chosen.account === account ? chosen.day : null);
  const day = $derived(chosenDay ?? opening);
  $effect(() => {
    if (newestFirst.length > 0 && chosenDay === null) goTo(opening);
  });
  const ofDay = $derived(newestFirst.filter(({ date }) => date === day));
  const hidden = $derived(
    ofDay.length === 0 && all.some(({ date }) => date === day),
  );
  let dayBox = $state<HTMLElement>();
  let listBox = $state<HTMLElement>();
  /** Names the filters, to tell others apart. */
  const question = $derived(JSON.stringify(filters));
  /** The last changed operation, with the filters of that moment. */
  let changed = $state.raw({ id: "", question: "" });
  /** Whether that change took it out of the filters: it would seem to be lost. */
  const isGone = $derived.by(() => {
    if (changed.id === "" || changed.question !== question) return false;
    const has = (entries: Entry[]) =>
      entries.some(
        ({ transaction, income }) => (transaction ?? income).id === changed.id,
      );
    return has(all) && !has(newestFirst);
  });

  function goTo(day: string) {
    chosen = { account, day };
  }

  /** A day without any match would look like a search that found nothing. */
  function showMatch() {
    if (newestFirst.length > 0 && ofDay.length === 0) goTo(opening);
  }

  /** The calendar goes to what was saved, and the filters do not hide what is new. */
  function onsaved(saved: Saved) {
    const { date, id } = saved;
    if (rememberSaved(saved)) return;
    goTo(date);
    if (id === null) clearFilters();
    else changed = { id, question };
  }

  $effect(() => followOperations(onsaved));

  async function showSaved(saved: Saved) {
    chooseAccount(saved.account);
    onsaved(saved);
    // The button is gone.
    if (settings.transactions === "list") focusAdd();
    else await keepFocus();
  }

  /** What opened a dialog can be gone: then the keyboard goes on from the operations, not from the top. */
  async function keepFocus() {
    await tick();
    const { activeElement, body } = document;
    if (activeElement !== body) return;
    const box = settings.transactions === "list" ? listBox : dayBox;
    if (!box) {
      focusAdd();
      return;
    }
    box.focus({ preventScroll: true });
    if (box === dayBox) void revealDay();
  }

  /** On a phone, the operations of a day can be below the visible part. */
  async function revealDay() {
    await tick();
    dayBox?.firstElementChild?.scrollIntoView({ block: "nearest" });
  }

  function edit(entry: Entry) {
    if (entry.income) editingIncome = entry;
    else editing = entry;
  }

  function askDeletion(entry: Entry) {
    isDeleted = false;
    deleting = entry;
  }

  /** The form it was asked from has nothing left to change, even if the refresh then failed. */
  async function closeDeletion() {
    deleting = null;
    if (isDeleted) {
      // One after the other, so that the focus ends on what opened the form.
      await tick();
      editing = null;
      editingIncome = null;
    }
    await keepFocus();
  }

  const describe = (entry: Entry) =>
    entry.income
      ? describeIncome(entry.income)
      : describeTransaction(entry.transaction);

  function describeIncome({ kind, asset, account, date }: Income): string {
    return t().income.deleteText(
      t().income.kinds[kind],
      asset === null ? accountName(account) : assetName(asset),
      dateText(date),
    );
  }

  function amounts({ kind, gross, tax, currency }: Income): string {
    const money = (value: string) => formatPrice(value, currency, language());
    if (isCost(kind)) return t().income.paid(money(gross));
    return t().income.amounts(money(gross), isSome(tax) ? money(tax) : null);
  }

  function describeTransaction(transaction: Transaction): string {
    return t().transactions.deleteText(
      t().transactions.kinds[transaction.kind],
      formatQuantity(transaction.quantity, language()),
      assetName(transaction.asset),
      dateText(transaction.date),
    );
  }
</script>

{#snippet transactionCells(transaction: Transaction)}
  <th scope="row">
    {assetName(transaction.asset)}
    {#if transaction.note}
      <small>{transaction.note}</small>
    {/if}
    <RowLabels kind="transaction" id={transaction.id} />
  </th>
  <td data-label={t().fields.date}>
    {momentText(transaction.date, transaction.time)}
  </td>
  <td data-label={t().fields.kind} class="kind">
    {t().transactions.kinds[transaction.kind]}
  </td>
  <td data-label={t().fields.account} class="account">
    {accountName(transaction.account)}
  </td>
  <td data-label={t().fields.quantity} class="number">
    {formatQuantity(transaction.quantity, language())}
  </td>
  <td data-label={t().fields.unit_price} class="number">
    {formatPrice(transaction.unitPrice, transaction.priceCurrency, language())}
  </td>
  <td data-label={t().fields.fee} class="number">
    {formatPrice(transaction.fee, transaction.feeCurrency, language())}
  </td>
{/snippet}

{#snippet incomeCells(income: Income)}
  <th scope="row">
    {income.asset === null
      ? t().income.kinds.interest
      : assetName(income.asset)}
    {#if income.note}<small>{income.note}</small>{/if}
    <RowLabels kind="income" id={income.id} />
  </th>
  <td data-label={t().fields.date}>{dateText(income.date)}</td>
  <td data-label={t().fields.kind} class="kind">
    {t().income.kinds[income.kind]}
  </td>
  <td data-label={t().fields.account} class="account">
    {accountName(income.account)}
  </td>
  <td colspan="3" class="number">{amounts(income)}</td>
{/snippet}

{#snippet operations(entries: Entry[], ofOneDay = false)}
  <Pages items={entries} {question}>
    {#snippet children(page: Entry[])}
      {#if isNarrow.current}
        <OperationRows entries={page} {ofOneDay} onopen={edit} />
      {:else}
        <table>
          <thead>
            <tr>
              <th scope="col">{t().fields.asset}</th>
              <th scope="col">{t().fields.date}</th>
              <th scope="col">{t().fields.kind}</th>
              <th scope="col">{t().fields.account}</th>
              <th scope="col" class="number">{t().fields.quantity}</th>
              <th scope="col" class="number">{t().fields.unit_price}</th>
              <th scope="col" class="number">{t().fields.fee}</th>
              <td></td>
            </tr>
          </thead>
          <tbody>
            {#each page as entry ((entry.income ?? entry.transaction).id)}
              <tr>
                {#if entry.income}
                  {@render incomeCells(entry.income)}
                {:else}
                  {@render transactionCells(entry.transaction)}
                {/if}
                <td class="row-actions">
                  <RowActions
                    name={describe(entry)}
                    onedit={() => {
                      edit(entry);
                    }}
                    ondelete={() => {
                      askDeletion(entry);
                    }}
                  />
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {/snippet}
  </Pages>
{/snippet}

<header class="wrap">
  <h1>{t().nav.transactions}</h1>
  {#if all.length > 0}
    <div class="periods views" role="group" aria-label={t().calendar.show}>
      {#each TRANSACTION_VIEWS as view (view)}
        <button
          type="button"
          aria-pressed={settings.transactions === view}
          onclick={() => {
            settings.transactions = view;
            saveSettings();
          }}
        >
          {t().calendar.views[view]}
        </button>
      {/each}
    </div>
  {/if}
</header>

{#if account}
  <p class="hint spaced">{t().accounts.only(accountName(account))}</p>
  <SavedElsewhere onshow={showSaved} />
{/if}
{#if all.length > 0}
  <OperationFilters
    {kinds}
    {assets}
    isMixed={trades.length > 0 && incomes.length > 0}
    shown={newestFirst.length}
    total={all.length}
    onchange={showMatch}
  />
  <div role="status" class={{ notice: isGone }}>
    {#if isGone}<p>{t().filters.gone}</p>{/if}
  </div>
{/if}
{#if newestFirst.length === 0}
  <p class="empty">
    {#if all.length > 0}
      {t().filters.nothing}
    {:else if !ready}
      {t().transactions.needs}
    {:else}
      {account
        ? t().accounts.noEntry(accountName(account))
        : t().transactions.empty}
    {/if}
  </p>
{:else}
  {#if settings.transactions === "list"}
    <section
      class="listed"
      aria-label={t().calendar.views.list}
      tabindex="-1"
      bind:this={listBox}
    >
      {@render operations(newestFirst)}
    </section>
  {:else}
    <Calendar {counts} {day} onchoose={goTo} onpress={revealDay} />
    <section aria-labelledby="day-title" tabindex="-1" bind:this={dayBox}>
      <h2 id="day-title">{formatDay(day, language())}</h2>
      {#if ofDay.length === 0}
        <p class="hint">
          {hidden ? t().calendar.hidden : t().calendar.none}
        </p>
      {:else}
        <!-- Another day starts at its first page. -->
        {#key day}
          {@render operations(ofDay, true)}
        {/key}
      {/if}
      <div class="actions start">
        <button
          disabled={!ready}
          onclick={() => (editing = { transaction: null, date: day })}
        >
          {t().calendar.add}
        </button>
        <button
          disabled={entities.accounts.length === 0}
          onclick={() => (editingIncome = { income: null, date: day })}
        >
          {hasShortSales() ? t().calendar.addAnyIncome : t().calendar.addIncome}
        </button>
      </div>
    </section>
  {/if}
{/if}

{#if editing}
  {const { transaction } = $derived(editing)}
  <TransactionForm
    {transaction}
    date={editing.date}
    ondelete={transaction
      ? () => {
          askDeletion({ date: transaction.date, transaction });
        }
      : undefined}
    onsaved={(date: string, account: string) => {
      onsaved({ date, account, id: editing?.transaction?.id ?? null });
    }}
    onclose={() => {
      editing = null;
      void keepFocus();
    }}
  />
{/if}
{#if editingIncome}
  {const { income } = $derived(editingIncome)}
  <IncomeForm
    {income}
    date={editingIncome.date}
    ondelete={income
      ? () => {
          askDeletion({ date: income.date, income });
        }
      : undefined}
    onsaved={(date: string, account: string) => {
      onsaved({ date, account, id: editingIncome?.income?.id ?? null });
    }}
    onclose={() => {
      editingIncome = null;
      void keepFocus();
    }}
  />
{/if}
{#if deleting}
  {const entry = $derived(deleting)}
  {const { income } = $derived(entry)}
  <DeleteDialog
    title={income ? t().income.delete : t().transactions.delete}
    text={income?.kind === "dividend" || income?.kind === "owed_dividend"
      ? `${describe(entry)}. ${t().income.staysDeleted}`
      : revealed(() => describe(entry))}
    remove={() =>
      entry.income
        ? api.deleteIncome(entry.income.id)
        : api.deleteTransaction(entry.transaction.id)}
    change={entry.transaction && { kind: "delete", id: entry.transaction.id }}
    onremoved={() => {
      isDeleted = true;
      return Promise.resolve();
    }}
    onclose={closeDeletion}
  />
{/if}
