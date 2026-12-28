<script lang="ts">
  import { type Group, returnStep, type Step } from "../lib/allocation";
  import { formatPercent } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { t } from "../lib/state.svelte";
  import { treemap } from "../lib/treemap";

  interface Props {
    /** From the largest, and the others last: their names, and what to say of them, which starts with the name. */
    items: { key: string; name: string; group: Group; text: string }[];
  }

  let { items }: Props = $props();

  const id = $props.id();
  const HEIGHT = 320;
  /** Height of a line without larger texts, and the width of a letter for this height, about. */
  const LINE = 18;
  const LETTER = 0.42;
  const PADDING = 6;
  /** The least width of a rectangle with a sign. */
  const SIGN = 10;
  /** Fewer letters of a name than this say nothing. */
  const MIN_LETTERS = 5;
  const STEPS: Step[] = ["loss-2", "loss-1", "flat", "gain-1", "gain-2"];

  const texts = $derived(t().allocation);
  let width = $state(0);
  /** A phone can double the size of the texts. */
  let measured = $state(0);
  const line = $derived(measured || LINE);
  let map: HTMLElement | undefined;
  let chosen = $state("");

  const drawn = $derived.by(() => {
    const some = items
      .map((item) => ({ ...item, size: Number(item.group.value) }))
      .filter(({ size }) => size > 0)
      .sort((a, b) => b.size - a.size);
    const rects = treemap(
      some.map(({ size }) => size),
      width,
      HEIGHT,
    );
    return some.flatMap((item, index) => {
      const rect = rects[index];
      if (!rect) return [];
      const { returnPercent } = item.group;
      const step = returnStep(returnPercent);
      return [{ ...item, rect, step, lines: linesOf(item.name, item, rect) }];
    });
  });
  /** What is chosen can go with another grouping. */
  const current = $derived(
    Math.max(
      drawn.findIndex(({ key }) => key === chosen),
      0,
    ),
  );
  const read = $derived(drawn[current]);

  /** What fits: the name and the return, or the return, or only its sign. */
  function linesOf(
    name: string,
    { group: { returnPercent } }: { group: Group },
    { width, height }: { width: number; height: number },
  ): string[] {
    const letters = Math.floor((width - 2 * PADDING) / (LETTER * line));
    const rows = Math.floor((height - PADDING) / line);
    const percent =
      returnPercent === null ? "" : formatPercent(returnPercent, language());
    const sign = /^[+-]/.exec(percent)?.[0] ?? "";
    const short =
      percent.length <= letters && rows >= 1
        ? percent
        : width >= SIGN && height >= line
          ? sign
          : "";
    // By character: some of them are two units long.
    const all = Array.from(name);
    const isNamed =
      letters >= Math.min(all.length, MIN_LETTERS) && rows >= (short ? 2 : 1);
    const cut =
      all.length > letters
        ? `${all
            .slice(0, letters - 1)
            .join("")
            .trim()}…`
        : name;
    return [isNamed ? cut : "", short].filter((line) => line !== "");
  }

  function point({ clientX, clientY }: PointerEvent) {
    const { left, top } = map?.getBoundingClientRect() ?? { left: 0, top: 0 };
    const [x, y] = [clientX - left, clientY - top];
    const found = drawn.find(
      ({ rect }) =>
        x >= rect.x &&
        x <= rect.x + rect.width &&
        y >= rect.y &&
        y <= rect.y + rect.height,
    );
    if (found) chosen = found.key;
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const last = drawn.length - 1;
    const target = {
      ArrowLeft: current - 1,
      ArrowUp: current - 1,
      ArrowRight: current + 1,
      ArrowDown: current + 1,
      Home: 0,
      End: last,
    }[event.key];
    if (target === undefined) return;
    event.preventDefault();
    chosen = drawn[Math.min(Math.max(target, 0), last)]?.key ?? "";
  }
</script>

<p {id} class="hint">{texts.mapHint}</p>
<!-- A name written from right to left must not turn the figures after it. -->
<p class="map-read" aria-hidden="true">
  {#if read}<bdi>{read.name}</bdi>{read.text.slice(read.name.length)}{/if}
</p>
<div
  class="map"
  role="slider"
  tabindex="0"
  aria-label={texts.mapLabel}
  aria-describedby={id}
  aria-valuemin={1}
  aria-valuemax={drawn.length}
  aria-valuenow={current + 1}
  aria-valuetext={read?.text}
  bind:this={map}
  bind:clientWidth={width}
  onpointerdown={point}
  onpointermove={point}
  {onkeydown}
>
  <span bind:clientHeight={measured} aria-hidden="true">0</span>
  {#if width > 0}
    <svg {width} height={HEIGHT} aria-hidden="true">
      {#each drawn as { key, rect, step, lines }, index (key)}
        <!-- An inner drawing cuts what goes out of it, even with very large texts. -->
        <svg {...rect}>
          <rect
            class={["tile", step, { current: index === current }]}
            x="1.5"
            y="1.5"
            width={Math.max(rect.width - 3, 0)}
            height={Math.max(rect.height - 3, 0)}
            rx="3"
          />
          {const isSign = $derived(
            lines.length === 1 && lines[0]?.length === 1,
          )}
          {#each lines as text, row (row)}
            <text
              class={step}
              x={isSign ? rect.width / 2 : PADDING}
              y={(row + 1) * line}
              text-anchor={isSign ? "middle" : "start"}
            >
              {text}
            </text>
          {/each}
        </svg>
      {/each}
    </svg>
  {/if}
</div>
<ul class="steps">
  {#each STEPS as step (step)}
    <li>
      <svg width="16" height="16" aria-hidden="true">
        <rect
          class={["tile", step]}
          x="1"
          y="1"
          width="14"
          height="14"
          rx="3"
        />
      </svg>
      {texts.steps[step]}
    </li>
  {/each}
</ul>
