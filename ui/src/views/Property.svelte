<script lang="ts">
  import { tick } from "svelte";

  import ItemDetails from "../components/ItemDetails.svelte";
  import ItemForm from "../components/ItemForm.svelte";
  import ItemValueForm from "../components/ItemValueForm.svelte";
  import type { KnownItem } from "../lib/api";
  import { formatMoney } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { dateText, entities, t } from "../lib/state.svelte";

  /** Things without a market price, and debts, with their values of today. */
  let adding = $state(false);
  let updating = $state.raw<KnownItem | null>(null);
  let openedId = $state<string | null>(null);
  /** Where the list was when an item was opened. */
  let position = 0;

  const texts = $derived(t().property);
  const opened = $derived(entities.items.find(({ id }) => id === openedId));
  /** What is sold or repaid comes last. */
  const groups = $derived(
    [
      { title: texts.owned, debt: false },
      { title: texts.owed, debt: true },
    ]
      .map(({ title, debt }) => {
        const items = entities.items.filter((item) => item.debt === debt);
        const isEnded = ({ current }: KnownItem) => current?.ended === true;
        const sorted = [
          ...items.filter((item) => !isEnded(item)),
          ...items.filter(isEnded),
        ];
        return { title, items: sorted };
      })
      .filter(({ items }) => items.length > 0),
  );

  function about({ current, debt }: KnownItem): string {
    if (!current) return "";
    const day = dateText(current.date);
    if (current.ended) return debt ? texts.repaid(day) : texts.sold(day);
    return current.old ? texts.old(day) : texts.of(day);
  }

  async function open(item: KnownItem) {
    position = scrollY;
    openedId = item.id;
    await tick();
    scrollTo(0, 0);
  }

  async function close() {
    openedId = null;
    await tick();
    scrollTo(0, position);
  }
</script>

{#if opened}
  <ItemDetails item={opened} onback={close} />
{:else}
  <header>
    <h1>{t().nav.property}</h1>
    <button class="primary" onclick={() => (adding = true)}>
      {t().property.add}
    </button>
  </header>
  <p class="hint">{texts.explained}</p>
  {#each groups as { title, items } (title)}
    <section>
      <header><h2>{title}</h2></header>
      <table aria-label={title}>
        <thead>
          <tr>
            <th scope="col">{t().fields.name}</th>
            <th scope="col">{t().fields.kind}</th>
            <th scope="col" class="number">{texts.today}</th>
            <td></td>
          </tr>
        </thead>
        <tbody>
          {#each items as item (item.id)}
            <tr>
              <th scope="row">
                {item.name}
                {#if item.note}<small>{item.note}</small>{/if}
              </th>
              <td data-label={t().fields.kind}>{texts.kinds[item.kind]}</td>
              <td data-label={texts.today} class="number">
                <div>
                  {item.current
                    ? formatMoney(
                        item.current.amount,
                        item.currency,
                        language(),
                      )
                    : texts.noValue}
                  <small>{about(item)}</small>
                </div>
              </td>
              <td class="row-actions">
                <button
                  aria-label={t().actions.of(texts.update, item.name)}
                  onclick={() => (updating = item)}
                >
                  {texts.update}
                </button>
                <button
                  aria-label={t().actions.of(t().actions.details, item.name)}
                  onclick={() => open(item)}
                >
                  {t().actions.details}
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {:else}
    <p class="empty">{texts.empty}</p>
  {/each}
{/if}

{#if adding}
  <ItemForm item={null} onclose={() => (adding = false)} />
{/if}
{#if updating}
  <ItemValueForm item={updating} onclose={() => (updating = null)} />
{/if}
