<script lang="ts" module>
  /** Drawn for this application, on 24 × 24 units. */
  const SHAPES = {
    overview: "M4 4v16h16M8 14l4-5 3 3 5-6",
    transactions: "M4 8h15M15 4l4 4-4 4M20 16H5M9 12l-4 4 4 4",
    assets: "M12 3a9 9 0 1 0 9 9h-9zM16 3.5A9 9 0 0 1 20.5 8H16z",
    check: "M5 13l4 4L19 7",
    warning: "M12 4L2.5 20h19zM12 10v4M12 17h.01",
    unknown:
      "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.3-1 .8-1 1.7M12 17h.01",
    accounts: "M3 9l9-5 9 5zM5 12v5M10 12v5M14 12v5M19 12v5M3 20h18",
    analysis: "M4 4h16v16H4zM12 4v16M12 13h8",
    alerts: "M5 17h14l-2-3v-4a5 5 0 0 0-10 0v4zM10 20h4M12 3v2",
    property: "M3 11l9-8 9 8M5 9.5V20h14V9.5M10 20v-6h4v6",
    rates:
      "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M3 12h18M12 3c-5 5-5 13 0 18 5-5 5-13 0-18",
    settings:
      "M4 7h7M17 7h3M11 7a3 3 0 1 0 6 0 3 3 0 1 0-6 0M4 17h3M13 17h7M7 17a3 3 0 1 0 6 0 3 3 0 1 0-6 0",
    more: "M5 12h.01M12 12h.01M19 12h.01",
    unfold: "M6 9l6 6 6-6",
    buy: "M12 4v14M6 12l6 6 6-6",
    sell: "M12 20V6M6 12l6-6 6 6",
    income:
      "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M15 9.5c-1-1.5-6-1.5-6 .8 0 2.4 6 1 6 3.4 0 2.3-5 2.3-6 .8M12 6v2M12 16v2",
    cash: "M3 6h18v12H3zM9.5 12a2.5 2.5 0 1 0 5 0 2.5 2.5 0 1 0-5 0M6 9v.01M18 15v.01",
    import: "M12 4v11M7 10l5 5 5-5M4 20h16",
    add: "M12 5v14M5 12h14",
    // Those of the calendar. The dot stands for an operation.
    previous: "M15 5l-7 7 7 7",
    next: "M9 5l7 7-7 7",
    hide: "M2 12c5-8 15-8 20 0-5 8-15 8-20 0M9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0",
    unhide:
      "M2 12c5-8 15-8 20 0-5 8-15 8-20 0M9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0M4 20L20 4",
    refresh: "M20 12a8 8 0 1 1-2.5-5.8L20 8.5M20 3v5.5h-5.5",
    sync: "M7 3h10v18H7zM10 18h4M2 9v6M22 9v6",
    previousBusy: "M19 5l-7 7 7 7M4 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0",
    nextBusy: "M5 5l7 7-7 7M18 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0",
    filter: "M4 6h16M7 12h10M10 18h4",
    edit: "M4 20l1-4L16 5l3 3L8 19zM13.5 7.5l3 3",
    delete: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5",
  };
  export type IconName = keyof typeof SHAPES;
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<!-- The text or the name of its button says what it means. -->
<svg class={["icon", name]} viewBox="0 0 24 24" aria-hidden="true">
  <path d={SHAPES[name]} />
</svg>
