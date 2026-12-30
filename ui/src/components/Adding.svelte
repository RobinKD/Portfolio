<script lang="ts">
  import { tick } from "svelte";

  import { today } from "../lib/format";
  import { asked, showSection } from "../lib/navigation.svelte";
  import type { Saved } from "../lib/saved.svelte";
  import { entities, hasShortSales, t } from "../lib/state.svelte";
  import { update } from "../lib/update.svelte";
  import AccountForm from "./AccountForm.svelte";
  import CashForm from "./CashForm.svelte";
  import FormDialog from "./FormDialog.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import IncomeForm from "./IncomeForm.svelte";
  import ItemForm from "./ItemForm.svelte";
  import NewAsset from "./NewAsset.svelte";
  import TransactionForm from "./TransactionForm.svelte";

  /** Asks what to add, then shows its form, after those of the account and the asset it needs. */
  interface Props {
    /** Called as soon as it is saved. */
    onsaved: (saved: Saved, isOperation: boolean) => void;
    onclose: () => void;
  }

  let { onsaved, onclose }: Props = $props();

  const COMMON = {
    buy: "buy",
    sell: "sell",
    income: "income",
    cash: "cash",
    item: "property",
  } as const satisfies Record<string, IconName>;
  const RARE = {
    short_sell: "sell",
    buy_back: "buy",
    cost: "income",
    asset: "assets",
    account: "accounts",
    import: "import",
  } as const satisfies Record<string, IconName>;
  type Kind = keyof typeof COMMON | keyof typeof RARE;
  const groups = [COMMON, RARE].map(
    (group) => Object.entries(group) as [Kind, IconName][],
  );

  const texts = $derived(t().adding);
  let chosen = $state<Kind | null>(null);
  /** What is on screen: the choice, then one form at a time. */
  let step = $state<Kind | "choice" | null>("choice");
  // Everything is replaced when it is read again.
  const before = entities.transactions;
  /** Also when only the refresh failed. */
  let isSaved = false;

  /** Units sold short are bought back, and cost something. */
  const isEarly = (kind: Kind) =>
    (kind === "buy_back" || kind === "cost") && !hasShortSales();

  /** What the chosen kind cannot do without. */
  function missing(): "account" | "asset" | null {
    if (["item", "import", "asset", "account"].includes(chosen ?? ""))
      return null;
    if (entities.accounts.length === 0) return "account";
    const canBeWithout = chosen === "income" || chosen === "cash";
    return entities.assets.length === 0 && !canBeWithout ? "asset" : null;
  }

  async function choose(kind: Kind) {
    chosen = kind;
    if (kind !== "import") {
      step = missing() ?? kind;
      return;
    }
    onclose();
    await tick();
    // Its result is told there.
    showSection("settings");
    asked.import = true;
  }

  /** Goes on, unless the form was closed without adding what is needed. */
  function next() {
    const needed = missing();
    if (step !== chosen && step !== needed) {
      step = needed ?? chosen;
      return;
    }
    onclose();
    // The sections read again what they show.
    if (isSaved || entities.transactions !== before) update.entered += 1;
  }

  const saveOperation = (date: string, account: string) => {
    isSaved = true;
    onsaved({ date, account, id: null }, true);
  };
  const saveOther = (account: string) => {
    isSaved = true;
    onsaved({ date: today(), account, id: null }, false);
  };
</script>

{#snippet choices(group: [Kind, IconName][])}
  <ul class="results sections">
    {#each group as [kind, icon] (kind)}
      <li>
        <button
          type="button"
          disabled={isEarly(kind)}
          onclick={() => choose(kind)}
        >
          <Icon name={icon} />
          <span>
            {texts.kinds[kind]}
            {#if isEarly(kind)}<small>{texts.early}</small>{/if}
          </span>
        </button>
      </li>
    {/each}
  </ul>
{/snippet}

{#if step === "choice"}
  <FormDialog
    title={texts.title}
    cancelLabel={t().actions.close}
    submitLabel={null}
    menu
    submit={() => undefined}
    {onclose}
  >
    {#if entities.accounts.length === 0}
      <p class="hint">{texts.needsAccount}</p>
    {:else if entities.assets.length === 0}
      <p class="hint">{texts.needsAsset}</p>
    {/if}
    {#each groups as group, index (index)}
      {#if index > 0}<h3>{texts.rare}</h3>{/if}
      {@render choices(group)}
    {/each}
  </FormDialog>
{:else if step === "account"}
  <AccountForm account={null} onclose={next} />
{:else if step === "asset"}
  <NewAsset onclose={next} />
{:else if step === "income"}
  <IncomeForm onsaved={saveOperation} onclose={next} />
{:else if step === "cost"}
  <IncomeForm kind="borrow_fee" onsaved={saveOperation} onclose={next} />
{:else if step === "cash"}
  <CashForm entry={null} onsaved={saveOther} onclose={next} />
{:else if step === "item"}
  <ItemForm
    item={null}
    onsaved={() => {
      saveOther("");
    }}
    onclose={next}
  />
{:else if step !== null && step !== "import"}
  <TransactionForm
    transaction={null}
    kind={step}
    onsaved={saveOperation}
    onclose={next}
  />
{/if}
