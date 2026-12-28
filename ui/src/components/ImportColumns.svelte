<script lang="ts">
  import {
    api,
    IMPORT_FIELDS,
    type ImportChoices,
    type ImportField,
    type ImportTable,
  } from "../lib/api";
  import { FormError } from "../lib/errors";
  import { recall } from "../lib/imports";
  import { errorText, t } from "../lib/state.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";
  import ImportRows from "./ImportRows.svelte";

  /** What each column of a table holds: the first step of its import. */
  interface Props {
    table: ImportTable;
    /** What the file suggests. */
    suggested: ImportChoices;
    onimported: (rows: number, newAssets: number) => Promise<void>;
    onclose: () => void;
  }

  let { table: first, suggested, onimported, onclose }: Props = $props();

  /** Fields that few files have. */
  const RARE = IMPORT_FIELDS.indexOf("time");
  const SEPARATORS = [";", ",", "\t", "|"] as const;

  // The dialog is created anew for each file.
  // svelte-ignore state_referenced_locally
  let table = $state.raw(first);
  // svelte-ignore state_referenced_locally
  let choices = $state(recall(first, suggested));
  let error = $state.raw<unknown>(null);
  let planning = $state(false);

  const texts = $derived(t().exchange);
  const separator = $derived(
    SEPARATORS.find((known) => known === table.separator) ?? ";",
  );
  const columns = $derived([
    { value: "", label: texts.noColumn },
    ...table.columns.map(({ name, examples }, position) => {
      const known = name || texts.column(position + 1);
      const label =
        examples.length > 0
          ? texts.examples(known, examples.join("; "))
          : known;
      return { value: String(position), label };
    }),
  ]);

  async function readAgain(separator: string, hasHeader: boolean) {
    error = null;
    try {
      const file = await api.readImport(separator, hasHeader);
      if (file.table === null) return;
      table = file.table;
      choices = recall(file.table, file.choices);
    } catch (cause) {
      error = cause;
    }
  }

  function choose(field: ImportField, column: string) {
    if (column === "") Reflect.deleteProperty(choices.columns, field);
    else choices.columns[field] = Number(column);
  }

  function submit() {
    if (choices.columns.date === undefined) {
      throw new FormError("no_date_column");
    }
    planning = true;
  }
</script>

{#snippet fields(names: readonly ImportField[])}
  <div class="grid">
    {#each names as field (field)}
      <Choice
        label={texts.fields[field]}
        bind:value={
          () => String(choices.columns[field] ?? ""),
          (column) => {
            choose(field, column);
          }
        }
        options={columns}
      />
    {/each}
  </div>
{/snippet}

<FormDialog
  title={texts.import}
  submitLabel={texts.next}
  wide
  {submit}
  {onclose}
>
  <p>{texts.table(table.rows)}</p>
  <Choice
    label={texts.separator}
    bind:value={
      () => separator, (chosen) => void readAgain(chosen, table.hasHeader)
    }
    options={SEPARATORS.map((value) => ({
      value,
      label: texts.separators[value],
    }))}
  />
  <Choice
    label={texts.header}
    bind:value={
      () => (table.hasHeader ? "yes" : "no"),
      (chosen) => void readAgain(separator, chosen === "yes")
    }
    options={(["yes", "no"] as const).map((value) => ({
      value,
      label: texts.headers[value],
    }))}
  />
  {#if error !== null}
    <p class="error" role="alert">{errorText(error)}</p>
  {/if}
  <h3>{texts.columns}</h3>
  <p class="hint">{texts.columnsHint}</p>
  {@render fields(IMPORT_FIELDS.slice(0, RARE))}
  <details>
    <summary>{texts.moreColumns}</summary>
    {@render fields(IMPORT_FIELDS.slice(RARE))}
  </details>
</FormDialog>

{#if planning}
  <ImportRows
    {table}
    bind:choices
    {onimported}
    onclose={() => (planning = false)}
  />
{/if}
