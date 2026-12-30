/** English texts. Their type is the dictionary every other language must fill completely. */
export const en = {
  nav: {
    label: "Sections",
    overview: "Home",
    transactions: "Operations",
    assets: "Assets",
    accounts: "Accounts",
    analysis: "Analysis",
    alerts: "Alerts",
    property: "Property and debts",
    rates: "Exchange rates",
    settings: "Settings",
    more: "More",
    others: "Other sections",
  },
  actions: {
    add: "Add",
    edit: "Edit",
    delete: "Delete",
    save: "Save",
    cancel: "Cancel",
    retry: "Try again",
    back: "Back",
    details: "Details",
    close: "Close",
    of: (action: string, name: string) => `${action}: ${name}`,
  },
  adding: {
    title: "What do you want to add?",
    rare: "Less common",
    kinds: {
      buy: "A purchase",
      sell: "A sale",
      income: "A dividend or interest",
      cash: "A cash movement",
      item: "A property or a debt",
      short_sell: "A short sale",
      buy_back: "A buy back",
      cost: "A borrowing fee or a dividend owed",
      asset: "An asset",
      account: "An account",
      import: "A file to import",
    },
    early: "After a short sale",
    needsAccount:
      "An operation needs an account first: its form opens before the one you choose.",
    needsAsset:
      "A purchase or a sale needs an asset first: its form opens before.",
  },
  mood: {
    title: "Market mood",
    stocks: "Shares: the VIX",
    close: (value: string, day: string) => `${value} at the close of ${day}.`,
    place: (percent: string, others: number) =>
      `Higher than ${percent} of the ${String(others)} other trading days of the past year.`,
    meaning:
      "The VIX tells how much the prices of options expect the S&P 500, the large American companies, to move over the next 30 days. High means nervous, not “sell”; low means calm, not “buy”. Source: Yahoo Finance.",
    explanation: "What these numbers say",
    coins: "Cryptocurrencies: Fear & Greed",
    value: (value: string, sentiment: string | null) =>
      sentiment ? `${value} out of 100: ${sentiment}.` : `${value} out of 100.`,
    updated: (time: string) => `Value of ${time}.`,
    sentiments: {
      extreme_fear: "extreme fear",
      fear: "fear",
      neutral: "neutral",
      greed: "greed",
      extreme_greed: "extreme greed",
    },
    coinMeaning:
      "Index of CoinGecko, from 0 to 100. “Fear” and “greed” are the words of the source: they describe, and advise neither to buy nor to sell.",
    link: "Open CNN’s Fear & Greed",
    linkHint:
      "For the stock market. Opens in your browser, outside the application.",
    failed: "The latest value could not be fetched.",
    ask: "Ask for the latest values",
    choice: "Show the mood of the market in Analysis",
    choices: { on: "Yes", off: "No" },
    privacy:
      "If the mood of the market is shown, opening Analysis asks Yahoo Finance for the VIX and CoinGecko for its Fear & Greed index, at most every 6 hours, or only on request if the update above is off. These requests are the same for everyone. The link to CNN opens your browser: the application itself never contacts that site.",
  },
  allocation: {
    title: "Allocation",
    hint: (day: string) =>
      `At the prices of ${day}, whatever the chosen period.`,
    grouping: "Group by",
    groupings: {
      asset: "Asset",
      kind: "Type",
      account: "Account",
      currency: "Currency",
      tag: "Tag",
    },
    base: "Of what",
    bases: { holdings: "Holdings", net_worth: "Net worth" },
    currencies: { EUR: "Euro", USD: "US dollar" },
    untagged: "Without a tag",
    tagHint:
      "An asset with several tags counts whole in each of them, so the shares can add up to more than 100%. No map is drawn for this reason.",
    currencyHint:
      "The currency is that of the price, not of what a fund holds: a world ETF listed in euros counts as euros.",
    accountHint:
      "Opening an account shows its transactions, and makes it the account shown everywhere.",
    others: (count: number) => `Others (${String(count)})`,
    showAll: (count: number) => `Show all ${String(count)}`,
    showLess: "Show fewer",
    noShare: "no share",
    empty: "Nothing to share out: no units are held.",
    emptyWorth: "Nothing to share out: no units, cash or property.",
    leftOut: (names: string) =>
      `Left out, because their value is not known: ${names}. The totals and the shares are incomplete.`,
    openAccount: "See the transactions of this account",
    apart: "Total and what has no share",
    apartHint:
      "Shares are only of what is owned. What is owed is told here, so that the last line is the total of the home page.",
    counted: "Total shared out",
    shortOf: (asset: string, account: string) =>
      `${asset}, sold short (${account})`,
    buyBack: (cost: string) => `Gain or loss. Cost to buy back: ${cost}`,
    overdrawn: "Cash below zero",
    map: "Map",
    mapLabel: "Map of the shares",
    mapHint:
      "The area of a rectangle is its value, its colour the return since the purchase. Touch one, or use the arrow keys, to read it.",
    noReturn: "no known return",
    returnOf: (percent: string) => `${percent} since the purchase`,
    steps: {
      "loss-2": "−10% or less",
      "loss-1": "below 0",
      flat: "0 or none",
      "gain-1": "above 0",
      "gain-2": "+10% or more",
    },
  },
  ranking: {
    title: "Best and worst assets",
    sharedPeriod:
      "The period is shared: changing it here also changes that of the home page and of the comparison with an index, and the other way round.",
    order: "Order by",
    orders: { byGain: "Net gain", byReturn: "Return" },
    best: "Best",
    worst: "Worst",
    short: "with a short sale",
    noBest: {
      byGain: "No asset with a gain.",
      byReturn: "No asset with a positive return.",
    },
    noWorst: {
      byGain: "No asset with a loss.",
      byReturn: "No asset with a negative return.",
    },
    empty: "No asset was held during this period.",
    others: (count: number, names: string) =>
      `Between both lists: ${String(count)} (${names}).`,
    withoutReturn: (names: string) =>
      `Without a return, because no capital was invested during the period: ${names}.`,
    leftOut:
      "Not ranked, because their result is not known. The net gain is incomplete.",
    sum: (count: number) => `Assets with a known result (${String(count)})`,
    interest: "Interest of the accounts",
  },
  streaks: {
    title: "Months in a row with a purchase",
    hint: "Up to today, whatever the chosen period. A month counts from its first purchase, or once its purchases reach your goal, without fees. Short sales and what buys them back do not count.",
    current: "Current streak",
    longest: "Longest streak",
    months: (count: number) =>
      count === 1 ? "1 month" : `${String(count)} months`,
    range: (first: string, last: string) => `${first} to ${last}`,
    lastMonths: "Last 12 months",
    none: "no purchase",
    purchases: (count: number, sum: string) =>
      count === 1 ? `1 purchase, ${sum}` : `${String(count)} purchases, ${sum}`,
    unknown: "amount not known",
    counts: "counts",
    countsNot: "does not count",
    running: "in progress, does not count yet",
    empty: "No purchase yet.",
    incomplete:
      "An exchange rate is missing: some amounts are not known, and a month may be missing from the streaks.",
  },
  unsaved: {
    title: "Discard what you entered?",
    text: "It has not been saved.",
    stay: "Keep editing",
    leave: "Discard",
  },
  noteLength: (length: number, most: number) =>
    `${length.toLocaleString("en")} of ${most.toLocaleString("en")} characters`,
  filters: {
    search: "Search",
    searchHint: "Asset or note",
    open: "Filter",
    /** Contains the text of the button. */
    openActive: (count: number) =>
      count === 1
        ? "Filter, 1 active filter"
        : `Filter, ${String(count)} active filters`,
    searched: (text: string) => `Text: ${text}`,
    anyAsset: "All assets",
    tag: "Tag",
    anyTag: "Any or none",
    anotherTag: "Add another one",
    tagHint:
      "The tags of an asset count for its operations. Several tags: only what has all of them. Cash has no tags; it is in Accounts.",
    active: "Active filters",
    remove: (name: string) => `Remove the filter ${name}`,
    clear: "Remove all filters",
    count: (shown: number, total: number) =>
      `${shown.toLocaleString("en")} of ${total.toLocaleString("en")} operations shown`,
    nothing: "No operation matches these filters.",
    gone: "What you just changed is saved, but no longer matches these filters.",
  },
  tags: {
    title: "Tags",
    hint: "Type a name, then press Enter. A new tag is created when you save.",
    choose: "Choose a tag",
    create: (name: string) => `Create “${name}”`,
    remove: (name: string) => `Remove the tag ${name}`,
    added: (name: string) => `${name} added`,
    removed: (name: string) => `${name} removed`,
    found: (count: number) =>
      count === 1 ? "1 choice" : `${String(count)} choices`,
    more: (count: number) =>
      `${String(count)} more: type a part of the name to find them.`,
    nothing: "No other tag. Type a name to create one.",
    explained:
      "Tags sort your assets, transactions and income your way. They change no figure. Create them in the form of an asset, a transaction or an income.",
    empty: "No tag yet.",
    uses: (assets: number, transactions: number, incomes: number) => {
      const parts = [
        [assets, "asset", "assets"],
        [transactions, "transaction", "transactions"],
        [incomes, "income entry", "income entries"],
      ] as const;
      const used = parts
        .filter(([count]) => count > 0)
        .map(
          ([count, one, many]) => `${String(count)} ${count > 1 ? many : one}`,
        );
      return used.length > 0 ? used.join(", ") : "Not used";
    },
    rename: "Rename",
    renameTitle: "Rename the tag",
    join: "Join…",
    joinTitle: (name: string) => `Join ${name} with another tag`,
    joinWith: "Tag to keep",
    joinText: (from: string, into: string) =>
      `Everything that has ${from} gets ${into}, and ${from} is deleted.`,
    joinConfirm: "Join",
    delete: "Delete the tag?",
    deleteText: (name: string, uses: string) =>
      `${name}. ${uses}. The tag is removed from them; they stay.`,
    deleteUnused: (name: string) => `${name}. Nothing has it.`,
    same: (name: string, count: number) =>
      `${String(count)} tags have the name ${name}, probably because each device created one.`,
    joinSame: (name: string) => `Join: ${name}`,
    joinSameTitle: (name: string) => `Join the tags ${name}`,
    joinSameText: (name: string) =>
      `Everything that has one of these tags gets a single one, ${name}. The others are deleted.`,
  },
  pages: {
    previous: "Previous",
    next: "Next",
    range: (from: number, to: number, count: number) =>
      `${String(from)}–${String(to)} of ${String(count)}`,
  },
  loading: "Loading…",
  demo: "Demo: fictitious data, nothing is saved",
  fields: {
    account: "Account",
    amount: "Amount",
    annual_return: "Return per year, before inflation",
    asset: "Asset",
    condition: "Condition",
    crypto: "Cryptocurrencies",
    currency: "Currency",
    date: "Date",
    denominator: "Units before",
    expenses: "Expenses per year once independent",
    fee: "Fee",
    fees: "Fees over 12 months",
    gross: "Gross amount",
    inflation: "Inflation per year",
    kind: "Type",
    largest_account: "Largest account",
    largest_asset: "Largest asset",
    monthly_expenses: "Expenses per month",
    monthly_goal: "Goal per month",
    name: "Name",
    note: "Note",
    numerator: "Units after",
    other_currency: "Other currency",
    owed: "Still owed",
    password: "Password",
    password_repeated: "Repeat the password",
    percent: "Percentage",
    price: "Price",
    quantity: "Quantity",
    rate: "Dollars for one euro",
    received: "Amount received",
    reserve: "Emergency reserve",
    saving: "Saving per month",
    short_sales: "Short sales",
    start: "Starting wealth",
    symbol: "Symbol",
    tax: "Tax withheld",
    time: "Time",
    transaction: "Transaction",
    unit_price: "Unit price",
    value: "Value",
    withdrawal_rate: "Withdrawal rate per year",
  },
  withUnit: (field: string, unit: string) => `${field} (${unit})`,
  optional: (field: string) => `${field} (optional)`,
  accounts: {
    empty: "No account yet. An account is a place where you hold assets.",
    add: "New account",
    edit: "Edit account",
    delete: "Delete account?",
    deleteText: (name: string) => `“${name}” will be deleted.`,
    all: "All accounts",
    allHint: "Together, with property and debts.",
    shown: "Account shown",
    shownAs: (name: string) => `Account shown: ${name}`,
    choiceHint:
      "The home page, the operations and the analysis show only the account chosen here.",
    elsewhereHint:
      "This choice applies to the home page, the operations and the analysis. The section you are in does not depend on it.",
    titleOf: (title: string, name: string) => `${title}: ${name}`,
    only: (name: string) => `Only the account “${name}” is shown.`,
    noEntry: (name: string) => `No transaction in “${name}”.`,
    savedElsewhere: (saved: string, shown: string) =>
      `Saved in “${saved}”. This page only shows “${shown}”.`,
    savedForAll: (shown: string) =>
      `Saved. Property and debts only count for all accounts together. This page only shows “${shown}”.`,
    showAll: "Show all accounts",
    showSaved: "Show this account",
  },
  assetPage: {
    settings: "Asset settings",
    held: "What you have",
    never: "None yet.",
    byAccount: "See all the figures, account by account",
    incomesAndCosts: "Income and costs",
    addIncome: "Add a dividend",
    noIncome: "None yet.",
    notes: "Tags and note",
    buy: "Buy",
    sell: "Sell",
    buyBack: "Buy back",
    watchHint:
      "“Watch” keeps the asset on the home page with its price, without holding it.",
  },
  overview: {
    period: "Period",
    periods: {
      month: "One month",
      year_to_date: "Year to date, since January 1",
      year: "One year",
      five_years: "Five years",
      all: "All, since the first transaction, income or known balance",
      custom: "Dates of your choice",
    },
    /** On the buttons, whose full names are above. */
    shortPeriods: {
      month: "1 M",
      year_to_date: "YTD",
      year: "1 Y",
      five_years: "5 Y",
      all: "All",
      custom: "Dates…",
    },
    start: "First day",
    end: "Last day",
    range: (start: string, end: string) => `From ${start} to ${end}`,
    total: "Portfolio",
    allFigures: "See all the figures",
    figuresOf: (title: string) => `All the figures: ${title}`,
    /** The name of an amount that switches when it is touched. */
    switches: (what: string, to: string) => `${what}. Show ${to}`,
    inCurrency: { EUR: "in euros", USD: "in dollars" },
    gainsAs: {
      percent: "the gains in percent",
      money: "the gains in money",
    },
    gainsHint: "Touch an amount: gains in money or in percent.",
    since: {
      held: "since purchase",
      short: "since the short sale",
      mixed: "since purchase",
    },
    accounts: (count: number) => `${String(count)} accounts`,
    units: (units: string, isOne: boolean) =>
      `${units} ${isOne ? "unit" : "units"}`,
    /** Above the columns of the holdings, whose full names are in their hints. */
    gain: "Gain",
    gainPercent: "Gain in %",
    dividendsToConfirm: (count: number) =>
      count === 1
        ? "1 dividend to confirm"
        : `${String(count)} dividends to confirm`,
    splitsToDecide: (count: number) =>
      count === 1
        ? "1 split waits for your answer"
        : `${String(count)} splits wait for your answer`,
    inAccounts:
      "This asset is in several accounts. Choose one for its figures, its evolution and its sale.",
    byAccount: "By account",
    holdings: "Holdings",
    empty: "Nothing was held during this period.",
    marketValue: "Market value",
    investedCapital: "Invested capital",
    /** After the name of what is counted over the period. */
    ofPeriod: {
      month: "over 1 month",
      year_to_date: "since January 1",
      year: "over 1 year",
      five_years: "over 5 years",
      all: "over the whole history",
      custom: "over the period",
    },
    netGain: (period: string) => `Net gain ${period}`,
    returnPercent: (period: string) => `Return ${period}`,
    realisedGain: "Realised gain",
    unrealisedGain: "Unrealised gain (since purchase)",
    unrealisedPercent: "Return since purchase",
    assetPart: "Change of the asset",
    ratePart: "Effect of the exchange rate",
    parts: (currency: string) =>
      `The unrealised gain is what the asset gained in ${currency}, converted at the rate of the last day, plus what the exchange rate changed since the purchases.`,
    partsMissing: (dates: string) =>
      `The effect of the exchange rate cannot be told apart from the change of the asset: there is no rate for ${dates}, nor before.`,
    fees: "Fees",
    income: "Dividends and interest, net",
    incomeTax: "Tax withheld on income",
    averageUnitCost: "Average unit cost",
    sellAll: "Sell all",
    /** A holding of units sold short. */
    short: "short",
    owedUnits: (units: string) => `${units} to buy back`,
    toBuyBack: "Units to buy back",
    averageSalePrice: "Average sale price",
    countedValue: "Value counted (unrealised gain)",
    soldShort: "Sold short",
    buyBackCost: "Cost to buy back today",
    shortNote: (sold: string, cost: string) =>
      `Sold short: ${sold}, cost to buy back: ${cost}`,
    shortGain: "Unrealised gain (since the short sale)",
    shortPercent: "Return since the short sale",
    /** For purchases and short sales together. */
    mixedGain: "Unrealised gain (since purchase or short sale)",
    mixedPercent: "Return since purchase or short sale",
    shortCosts: "Borrowing fees and dividends owed",
    shortParts: (currency: string) =>
      `The unrealised gain is what the short sale gained in ${currency}, converted at the rate of the last day, plus what the exchange rate changed since the sales.`,
    shortHint:
      "These units are borrowed and will have to be bought back: you gain if the price falls, you lose if it rises. A price can rise without limit, so the loss can exceed the amount sold. This is not investment advice.",
    buyBackAll: "Buy back all",
    heldAndShort:
      "In Operations, correct or delete one of the transactions of this asset around that day: its type, date, quantity or account, for example.",
    incomplete: "Data missing",
    missing: "Enter this data to complete the results:",
    missingFetch:
      "Update, or link the asset to a source, to complete the results. You can also enter the data by hand:",
    priceOf: (date: string) => `Price of ${date}`,
    oldPrice: (date: string) => `Old price: ${date}`,
    oldPrices: (assets: string) => `Old prices: ${assets}`,
    oldOpening: (prices: string) =>
      `Old price at the start of the period: ${prices}`,
    oldRates: (rates: string) => `Old exchange rate used: ${rates}`,
    oldRate: (rate: string, day: string) => `the one of ${rate} for ${day}`,
    andOthers: (names: string, count: number) =>
      `${names} and ${String(count)} more`,
    uncertain: "Uncertain result: a split waits for your answer",
    missingPrice: (asset: string, date: string) =>
      `Price of ${asset} on ${date}, or the last one before`,
    missingRate: (date: string) =>
      `EUR/USD exchange rate on ${date}, or the last one before`,
    enter: "Enter",
  },
  chart: {
    title: "Evolution",
    measure: "Chart",
    options: "Chart options",
    none: "Nothing to draw for this period.",
    measures: {
      value: "Value",
      worth: "Net worth",
    },
    price: "Price",
    marketValue: "Market value",
    investedCapital: "Invested capital",
    sinceStart: (date: string) =>
      `Each day counts from the start of the period, ${date}.`,
    soldShort: "Sold short",
    netWorth: "Net worth",
    worthHint:
      "The cash of an account counts only from its first known balance on.",
    itemHint: "Property and debts count from their first known value on.",
    range: (name: string, low: string, high: string) =>
      `${name}: from ${low} to ${high}.`,
    keys: "Use the arrow keys to read each day, + and − to zoom.",
    zoomIn: "Zoom in",
    zoomOut: "Zoom out",
    seeAll: "See all",
    table: "Show as table",
    chart: "Show as chart",
    step: (days: number) => `One value every ${String(days)} days`,
    dashes: (assets: string) =>
      `Dashes: days on which the last price is more than a week old, for ${assets}`,
    oldGaps:
      "No value on days without a price from the week before. Add prices to the asset, or link it to a listing that has a history.",
    noRecent: "no recent price",
    onlyOld:
      "No value to show: no price is recent enough, only an older one is known. Add prices to the asset, or link it to a listing that has a history.",
    late: (first: string, needed: string) =>
      `The first known price is of ${first}, after your first transaction of ${needed}. Another listing may have an older history; else, add prices by hand.`,
    gaps: "No value on days when a price or an exchange rate is missing",
    nothing:
      "No value can be shown: a price or an exchange rate is missing on every day.",
    noReturn: "No capital was invested during this period.",
    adjusted:
      "Purchases and sales are shown in units of today, adjusted for later splits like the prices.",
    trades: "Purchases and sales",
    trade: (kind: string, date: string, quantity: string, price: string) =>
      `${kind}, ${date}: ${quantity} × ${price}`,
    converted: (price: string, entered: string) =>
      `${price} (converted; entered: ${entered})`,
    tradeWithoutRate: (
      kind: string,
      date: string,
      quantity: string,
      entered: string,
    ) =>
      `${kind}, ${date}: ${quantity} units, price entered: ${entered}. Not on the chart, because the exchange rate of that day is missing.`,
    others: (count: number) => `, and ${String(count)} more`,
  },
  market: {
    correct: "Correct a price",
    byHand: "Prices entered by hand",
    noneByHand: "None: every price is automatic.",
    noPrice: "No price yet.",
    day: "Day",
    previousDay: "Previous day",
    nextDay: "Next day",
    noOwnPrice: "No price on this day.",
    deletedDay: "The price of this day was deleted by hand.",
    usedInstead: (date: string) => `The one of ${date} is used.`,
    noneBefore: "There is none before either.",
    priceFrom: (date: string) => `price of ${date}`,
    editThis: "Edit this price",
    addThis: "Add a price for this day",
    deleteThis: "Delete this price",
    editOther: (date: string) => `Edit the price of ${date}`,
    tooManyMarks: (count: number) =>
      `${String(count)} prices entered by hand here: zoom in to see their marks.`,
    deleted: "Deleted by hand",
    staysDeleted:
      "No automatic price will replace it, unless you go back to the automatic price.",
    restore: "Back to the automatic price",
    restoreText: (date: string, price: string | null, source: string) =>
      `${price === null ? "" : `The price entered by hand, ${price}, is deleted. `}The price of ${date} is asked at once from ${source}. Until it arrives, or if the source has none for this day, the last price before is used, if there is one.`,
    restoring: (date: string) => `Asking for the price of ${date}…`,
    restored: (date: string, price: string) =>
      `The automatic price of ${date} is back: ${price}.`,
    notRestored: (date: string, reason: string) =>
      `The price of ${date} has not arrived. ${reason} The next update asks for it again. Until then, the last price before is used, if there is one.`,
    nothingToRestore: (date: string) =>
      `The source has no price for ${date}: the last price before is used, if there is one. You can enter one by hand.`,
    addPrice: "New price",
    editPrice: "Edit price",
    priceHint:
      "Prices are adjusted for splits: after a split, enter old prices in units of today. A price of the same day is replaced.",
    splits: "Splits",
    noSplit: "No split.",
    addSplit: "New split",
    editSplit: "Edit split",
    splitHint:
      "First day with the new number of units. For a 4-for-1 split, 1 unit before becomes 4 after. Enter a split only once it has taken effect.",
    ratio: (after: string, before: string) => `${after} for ${before}`,
    noRate: "No exchange rate yet. One is needed to add up euros and dollars.",
    perDay: "For each day",
    addRate: "New exchange rate",
    editRate: "Edit exchange rate",
    rateHint: "A rate of the same day is replaced.",
    delete: "Delete this value?",
    origins: { fetched: "Automatic", manual: "Entered by hand" },
  },
  update: {
    title: "Prices and exchange rates",
    start: "Update prices",
    running: (done: number, total: number) =>
      total === 0
        ? "Updating prices…"
        : `Updating prices: ${String(done)} of ${String(total)}`,
    nothing: "Nothing to update. Link an asset to a source to get its prices.",
    last: (time: string) => `Last update: ${time}`,
    incomplete: (time: string) => `Last update: ${time}, incomplete`,
    checked: (time: string) => `Prices for the alerts: ${time}`,
    hourly:
      "While the window is open, even minimised, the application also asks them about every hour for the prices that your active alerts need, if the update above is on or if the alerts are checked in the background.",
    automatic:
      "Update when the application opens, at most every 15 minutes, and propose the price of a new transaction",
    choices: {
      on: "Yes",
      off: "No, only on request",
    },
    privacy: [
      "Yahoo Finance and CoinGecko receive what you type in the asset search, the symbols of the linked assets, the dates and times asked for, such as those of a new transaction, and, like any website, your IP address. They never receive your quantities, amounts, accounts or notes.",
      "Yahoo Finance gives the prices of shares, funds and coins, the dividends and the exchange rates. Its service is unofficial and may stop working.",
      "Data provided by CoinGecko (www.coingecko.com/en/api), only for the coins linked to it. It gives one year of history.",
    ],
  },
  search: {
    label: "Name, symbol or ISIN",
    hint: "What you type is sent to Yahoo Finance and CoinGecko.",
    sources: {
      yahoo: "Yahoo Finance",
      coingecko: "CoinGecko (one year of history)",
    },
    nothing: "Nothing found.",
    unsupported: (currency: string | null) =>
      currency
        ? `Prices in ${currency}: only euros and US dollars are supported.`
        : "The currency of this listing is not known.",
    otherCurrency: (currency: string) => `This asset is in ${currency}.`,
    onlyCurrent: "Only its current price: no history.",
    doubtful:
      "The source only gives the current price of this listing: its charts would have no past. Another listing of the same asset, on another exchange, often has a history.",
    anyway: "Choose it anyway",
    byHand: "Enter by hand",
  },
  link: {
    add: "Link to a source",
    remove: "Unlink",
    removeText:
      "Prices will no longer be updated. Those already recorded are kept.",
    linked: (listing: string) => `Automatic prices: ${listing}`,
    onlyCurrent:
      "The source only gives the current price of this listing, and no history: the days before the first update have no value.",
    another: "Choose another listing",
    keep: "Keep this listing",
    none: "No source: prices are entered by hand.",
    replaces:
      "Automatic prices of another source are replaced. Transactions and prices entered by hand are kept.",
  },
  reportedSplit: {
    title: "Reported splits",
    found: (asset: string, ratio: string, date: string) =>
      `${asset}: split ${ratio} on ${date}.`,
    effect: (before: string, after: string) =>
      `If you apply it, ${before} units become ${after}.`,
    owedEffect: (before: string, after: string) =>
      `If you apply it, ${before} units to buy back become ${after}.`,
    everywhere:
      "These units and your answer are for all accounts together, not only the one shown.",
    apply: "Apply",
    ignore: "Ignore",
    hint: "Ignore it if the quantities you entered already count this split. Until you answer, the results of this asset are uncertain, and so are the totals that include it.",
  },
  reportedDividend: {
    title: "Dividends to confirm",
    found: (asset: string, account: string, date: string) =>
      `${asset}, ${account}, ex-dividend date ${date}`,
    amounts: (gross: string, quantity: string, amount: string) =>
      `${gross} gross: ${quantity} × ${amount}`,
    adjusted: "in units of today, after a split",
    entered: (date: string) =>
      `Probably already entered: a dividend on ${date}.`,
    owed: "To pay to the lender: these units were sold short. It counts as a cost.",
    someOwed:
      "Those of units sold short are owed to the lender: they count as costs.",
    confirm: "Confirm…",
    confirmTitle: "Confirm the dividend",
    save: "Confirm",
    ignore: "Ignore",
    hint: "Reported by the source of the price, before tax. They count in the results only once confirmed.",
    dateHint:
      "The payment date is not known: this is the first day without the dividend. Correct it, and the amounts, from the statement of your broker.",
    usualTax:
      "The tax is proposed at the rate of the last dividend of this asset in this account.",
    all: (count: number) => `Confirm all (${String(count)})`,
    allTitle: "Confirm all these dividends?",
    allText: (count: number) =>
      `${count === 1 ? "One dividend is" : `${String(count)} dividends are`} added at the gross amount, on the ex-dividend date, with no tax withheld (0). You can correct each one later in Operations.`,
    left: (count: number) =>
      `Left out, because probably already entered: ${String(count)}. Confirm or ignore them one by one.`,
    ignoreAll: (count: number) => `Ignore all (${String(count)})`,
    ignoreAllTitle: "Ignore all these dividends?",
    ignoreText:
      "They will not be proposed again. You can still enter a dividend by hand in Operations.",
  },
  assets: {
    empty: "No asset yet. Add the shares, funds or coins you hold.",
    all: "All assets",
    search: "Name or symbol",
    found: (count: number) =>
      count === 1 ? "1 asset found" : `${String(count)} assets found`,
    watched: "watched",
    add: "New asset",
    edit: "Edit asset",
    delete: "Delete asset?",
    deleteText: (name: string) =>
      `“${name}” will be deleted with its splits, prices and alerts.`,
    currency: "Change the currency?",
    currencyText: (from: string, to: string) =>
      `Prices entered by hand will not be converted: 100 ${from} will become 100 ${to}. Automatic prices, which are in ${from}, will be deleted. Transactions keep their amounts and their currency: correct those entered in the wrong one.`,
    currencyConfirm: "Change the currency",
    kinds: {
      stock: "Share",
      etf: "ETF",
      crypto: "Cryptocurrency",
      other: "Other",
    },
  },
  watched: {
    title: "Watched",
    allAccounts: "The same list for all accounts.",
    watch: "Watch",
    unwatch: "Stop watching",
    already: "Already watched",
    price: "Last price",
    dayChange: "Day’s change",
    noChange: (reason: string) => `No change of the day: ${reason}.`,
  },
  benchmark: {
    title: "Comparison with an index",
    choice: "Index",
    none: "None",
    suggestion:
      "What if the same money had been put into an index? Nothing is computed nor asked until you choose one. For example, watch an ETF that follows the MSCI World and reinvests its dividends (“accumulating” or “Acc”): in Assets, choose Add, then Watch next to a result.",
    choose: "Choose one of your watched assets to see the comparison.",
    firstUpdate:
      "The first update after this choice asks its source for its prices since your first transaction.",
    noPrices: (index: string) =>
      `There are no figures yet: ${index} has no price early enough for this period.`,
    onDemand:
      "Automatic updates are off, so nothing is asked until you use this button:",
    empty: "No holding to compare in this period.",
    holdings: "Your holdings",
    twin: "In the index",
    difference: "Difference",
    chart: "Evolution of your holdings and of the index",
    points: "The difference of the returns is in percentage points.",
    how: "Each purchase and sale is repeated on the same day with the index, for the same amount without the fees. Your holdings count their fees, dividends and withheld tax; the index has none of them.",
    distributing:
      "An index that pays out its dividends is at a disadvantage, because they are not counted: prefer one that reinvests them.",
    late: (day: string) =>
      `The first known price of the index is of ${day}: both sides only count from the next day, not from the start of the period.`,
    earlier:
      "An update asks for earlier prices of the index, if there are any.",
    oldTrades: (count: number, day: string, price: string) =>
      `Purchases or sales with an old price of the index: ${String(count)}. The first, of ${day}, uses the price of ${price}.`,
    leftOut: (names: string) =>
      `Not compared, on either side: ${names}. These figures can then differ from those of the home page.`,
    parts: {
      short: "short sales",
      cash: "cash",
      items: "property and debts",
      interest: "interest of accounts",
    },
    advice:
      "This only looks at the past, which says nothing about the future. This is not investment advice.",
  },
  risks: {
    title: "Risk analysis",
    explained:
      "Simple measures of what you own today, each compared with a limit. The first limits are only starting points, chosen by an AI agent when this application was written. They are not a standard: change them as you like. They describe, and advise nothing.",
    settings: "Limits and expenses",
    limit: (limit: string, minimum: boolean) =>
      minimum ? `Limit: at least ${limit}` : `Limit: at most ${limit}`,
    months: (count: string) => (count === "1" ? "1 month" : `${count} months`),
    monthsUnit: "months",
    sides: {
      below: "Below the limit",
      at: "Exactly at the limit, which is respected",
      above: "Above the limit",
    },
    minimumSides: {
      below: "Below the limit, which is a minimum",
      at: "Exactly at the limit, which is respected",
      above: "Above the limit, which is a minimum",
    },
    unknown: "Not computable",
    meanings: {
      largest_asset:
        "The part of your holdings that depends on the price of one asset. A broad ETF counts as one asset here, although it holds hundreds of companies.",
      largest_account:
        "The part of all your holdings and known cash that is in one account, whatever the chosen account. With a single account, it is 100%.",
      other_currency:
        "The part of your holdings with a price in another currency than the displayed one, whose value follows the exchange rate. The currency is that of the price, not of what a fund holds.",
      crypto: "The part of your holdings in assets of the type cryptocurrency.",
      fees: "The fees of your transactions of the last 12 months, compared with the capital invested on average over these months, as in the return. The running costs of a fund and borrowing fees are not counted.",
      reserve:
        "How long the cash of your accounts would pay for your expenses. Only accounts with a known balance count. Savings entered in “Property and debts” do not.",
      short_sales:
        "What buying back the units sold short would cost today, compared with the value of what you hold. This cost rises with their price.",
    },
    gaps: {
      nothing_held: "nothing with a value is held.",
      nothing_owned: "no units with a value and no known cash.",
      nothing_invested: "nothing was held during the last 12 months.",
      all_excluded: "you left out every asset you hold.",
      only_shorts:
        "there are only short sales, and nothing held to compare them with.",
      no_balance: "no cash balance is known.",
      no_expenses: "no monthly expenses are entered.",
      incomplete: "a value is not known.",
      failed: "a value is not known.",
    },
    reason: (reason: string) => `Reason: ${reason}`,
    assets: (names: string) => `Assets concerned: ${names}`,
    accounts: (names: string) => `Accounts concerned: ${names}`,
    enterExpenses: "Enter the monthly expenses",
    excluded: (count: number) => `Assets left out (${String(count)})`,
    exclude: "Leave an asset out of this check",
    leaveOut: "Leave out",
    chooseAsset: "Choose an asset",
    excludeHint:
      "It can no longer be the largest one, but it still counts in the total of the holdings.",
    include: (name: string) => `Count ${name} again`,
    off: (names: string) => `Turned off: ${names}`,
    allOff: "Every check is turned off.",
    oldOpening: (prices: string) =>
      `Old prices 12 months ago, used for the fees: ${prices}`,
    check: (name: string) => `Show “${name}”`,
    limitOf: (name: string, unit: string) => `Limit (${unit}): ${name}`,
    expensesHint:
      "In the displayed currency only. The FIRE simulator also uses these expenses, twelve times, as long as its own are empty.",
    ranges:
      "A limit goes from 0 to 100%, up to 1,000% for short sales, and up to 120 months for the reserve.",
    restore: "Restore the defaults",
    restored:
      "The first limits are back, and every check and asset counts again. The expenses stay. Save to apply.",
  },
  transactions: {
    title: "Transactions",
    empty: "No transaction yet.",
    needs: "Add an account and an asset first.",
    needsAccount: "To add a transaction, first add an account.",
    create: "Add a transaction",
    added: "The transaction is added.",
    add: "New transaction",
    edit: "Edit transaction",
    delete: "Delete transaction?",
    deleteText: (kind: string, quantity: string, asset: string, date: string) =>
      `${kind}, ${quantity} × ${asset}, ${date}`,
    kinds: {
      buy: "Purchase",
      sell: "Sale",
      short_sell: "Short sale",
      buy_back: "Buy back",
    },
    shortHint:
      "You sell units borrowed from your broker, to buy them back later. You gain if the price falls. If it rises, the loss can exceed the amount sold. This is not investment advice.",
    noTotal: "Total too large",
    buyBackHint: "You buy units sold short, to give them back to their lender.",
    hint: "Enter the price and the quantity as they were on that day, even if a split followed.",
  },
  blocked: {
    title: "Sales to change as well",
    text: "With this change, these sales would sell more than the account holds. Each one is offered what is left for it on its day. You can change these quantities; 0 deletes the sale.",
    correctText:
      "These sales sell more than the account holds. Each one is offered what is left for it on its day. You can change these quantities; 0 deletes the sale.",
    hint: "Everything is saved together, or nothing. The dates, prices and fees stay the same: remember to adjust the fees if needed.",
    sale: (quantity: string, price: string) =>
      `Sale of ${quantity} at ${price}`,
    quantity: "New quantity",
    deleted: "This sale will be deleted.",
    tooMuch: (held: string) => `Too much: ${held} left to sell at that moment.`,
    renewed:
      "The portfolio changed meanwhile, so nothing was saved. Here is the new proposal.",
    unblocked:
      "The portfolio changed meanwhile, so nothing was saved. Nothing blocks the change any more: you can save.",
    save: "Save everything",
    held: (quantity: string) => `Held at that moment: ${quantity}.`,
    fill: "Use this quantity",
    correct: "Correct the sales",
  },
  /** The same when purchases that buy back units sold short block the change. */
  blockedBuyBacks: {
    title: "Buy backs to change as well",
    text: "With this change, these purchases would buy back more than the account sold short. Each one is offered what is left to buy back on its day. You can change these quantities; 0 deletes the buy back.",
    correctText:
      "These purchases buy back more than the account sold short. Each one is offered what is left to buy back on its day. You can change these quantities; 0 deletes the buy back.",
    sale: (quantity: string, price: string) =>
      `Buy back of ${quantity} at ${price}`,
    deleted: "This buy back will be deleted.",
    tooMuch: (held: string) =>
      `Too much: ${held} left to buy back at that moment.`,
    held: (quantity: string) => `To buy back at that moment: ${quantity}.`,
    correct: "Correct the buy backs",
  },
  calendar: {
    show: "Show the transactions as",
    views: { calendar: "Calendar", list: "List" },
    previous: "Previous month",
    next: "Next month",
    previousBusy: "Previous month with operations",
    nextBusy: "Next month with operations",
    month: "Month",
    year: "Year",
    operations: {
      buy: "Purchase",
      sell: "Sale",
      short_sell: "Short sale",
      buy_back: "Buy back",
      dividend: "Dividend",
      interest: "Interest",
      borrow_fee: "Borrowing fee",
      owed_dividend: "Dividend owed",
    },
    /** Each for one or more. */
    counts: {
      buy: (count: number) =>
        count === 1 ? "1 purchase" : `${String(count)} purchases`,
      sell: (count: number) =>
        count === 1 ? "1 sale" : `${String(count)} sales`,
      short_sell: (count: number) =>
        count === 1 ? "1 short sale" : `${String(count)} short sales`,
      buy_back: (count: number) =>
        count === 1 ? "1 buy back" : `${String(count)} buy backs`,
      borrow_fee: (count: number) =>
        count === 1 ? "1 borrowing fee" : `${String(count)} borrowing fees`,
      owed_dividend: (count: number) =>
        count === 1 ? "1 dividend owed" : `${String(count)} dividends owed`,
      dividend: (count: number) =>
        count === 1 ? "1 dividend" : `${String(count)} dividends`,
      interest: (count: number) =>
        count === 1
          ? "1 interest payment"
          : `${String(count)} interest payments`,
    },
    none: "No operation on this day.",
    hidden: "The filters hide the operations of this day.",
    add: "Add on this day",
    addIncome: "Add income on this day",
    addAnyIncome: "Add income or a cost on this day",
  },
  income: {
    show: "Show",
    filters: {
      all: "Everything",
      trades: "Purchases and sales",
      incomes: "Dividends and interest",
    },
    title: "Dividends and interest",
    addTitle: "New dividend or interest",
    /** Once something was sold short. */
    addAnyTitle: "New income, or cost of a short sale",
    edit: "Edit the dividend or interest",
    editCost: "Edit the cost of a short sale",
    delete: "Delete this entry?",
    deleteText: (name: string, asset: string, date: string) =>
      asset ? `${name}, ${asset}, ${date}` : `${name}, ${date}`,
    staysDeleted:
      "If this dividend was proposed by the source, it will not be proposed again.",
    kinds: {
      dividend: "Dividend",
      interest: "Interest",
      borrow_fee: "Borrowing fee",
      owed_dividend: "Dividend owed to the lender",
    },
    paid: (amount: string) => `${amount} paid`,
    /** Under a gross amount. */
    withheld: (tax: string | null) =>
      tax === null ? "gross, no tax" : `gross, with ${tax} of tax`,
    costHints: {
      borrow_fee:
        "What your broker asks for lending you units sold short, on the day it is charged.",
      owed_dividend:
        "A dividend paid during a short sale belongs to the lender: your broker charges it to you. The date is that of the payment.",
    },
    noAsset: "None",
    amounts: (gross: string, tax: string | null) =>
      `${gross} gross, ${tax === null ? "no tax" : `${tax} of tax`} withheld`,
    hint: "The date of the payment. The tax is the part of the gross amount that you did not receive: 0 if none.",
  },
  cash: {
    title: "Cash",
    explained:
      "Optional. An account is followed from a known balance on: what it holds at the end of a day. Its sales, income, purchases and fees then change this balance by themselves.",
    today: "Cash today",
    allAccounts: "All",
    add: "Add cash",
    addTitle: "New cash entry",
    edit: "Edit cash entry",
    delete: "Delete this entry?",
    kinds: {
      balance: "Known balance",
      deposit: "Deposit",
      withdrawal: "Withdrawal",
    },
    transfer: "Transfer or exchange",
    balance: "Balance",
    from: "From the account",
    to: "To the account",
    entry: (kind: string, amount: string, account: string, date: string) =>
      `${kind}, ${amount}, ${account}, ${date}`,
    balanceHint:
      "The balance at the end of this day, with everything of this day. It can be negative.",
    /** For an account with units still sold short on the day of the balance. */
    shortBalanceHint:
      "This account has an open short sale on that day: enter the balance without the money received from it. That money is added when you buy back.",
    moveHint:
      "Counts only after a known balance of the account, which already includes everything until the end of its day.",
    notFollowed:
      "For now, a chosen account has no known balance: its cash is not followed.",
    gap: (computed: string, difference: string, estimated: boolean) =>
      `Computed balance on this day: ${computed}${estimated ? ", an estimate" : ""}. Difference: ${difference}. The balance you enter replaces the computed one.`,
    of: (amounts: string) => `Cash: ${amounts}`,
    since: (date: string) => `Known balance of ${date}`,
    negative:
      "The computed balance is negative: a deposit may be missing. A new known balance corrects it.",
    estimated:
      "Cash is an estimate: amounts in the other currency are converted with the rate of their day. A new known balance corrects them.",
    estimate: (amount: string) => `${amount} (estimate)`,
    missingRate: (currency: string) =>
      `${currency}: an exchange rate is missing, see the home page`,
    tooLarge: (currency: string) =>
      `${currency}: an amount is too large to calculate with`,
    disputed: (currency: string, date: string) =>
      `${currency}: two different balances are known on ${date}. Correct or delete one of them.`,
  },
  worth: {
    title: "Net worth",
    total: "Total",
    holdings: "Holdings",
    cash: "Cash",
    property: "Property",
    debts: "Debts",
    shortExchange: "Exchange rate on short sales",
    shortHint:
      "Your broker keeps the money of your short sales until you buy back. The exchange rate has changed since these sales: this line is what that money has gained or lost from it.",
    hint: (day: string) =>
      `On ${day}. The net gain and the return are only about the holdings.`,
    of: (total: string) => `Net worth: ${total}`,
    withoutItems:
      "Property and debts belong to no account: they count only with all accounts.",
  },
  /** Checks of the alerts while the application is closed. */
  background: {
    choice: "Check the alerts in the background",
    choices: {
      on: "Yes, about every hour",
      off: "No, only while the application is open",
    },
    states: {
      none: "Alerts are only checked while the application is open.",
      off: "Alerts are only checked while the application is open.",
      impossible:
        "Alerts are only checked while the application is open: checking them while it is closed needs a session managed by systemd, which this system does not have.",
      forbidden:
        "Android does not allow the notifications of the application: alerts are only checked while it is open. You can change your mind here or in the settings of Android.",
      idle: "Without an active alert, nothing is checked in the background.",
      on: "Alerts are also checked about every hour while the application is closed, and a notification tells you.",
    },
    allow: "Allow notifications",
    offer: "Also check in the background…",
    question: "Also check the alerts while the application is closed?",
    explained:
      "About every hour, the application checks your alerts and tells you with a notification if one is reached.",
    privacy:
      "A check in the background contacts Yahoo Finance and CoinGecko, so about every hour. They receive the symbols of the assets that your alerts watch, or of everything you hold if an alert is about the value of the portfolio, the dates asked for and your IP address, never your quantities, amounts, accounts or notes.",
    permission: "You then have to allow the notifications in Android.",
    later:
      "Otherwise, your alerts are still checked while the application is open. You can change your mind in the settings of the application.",
    delays:
      "Android chooses the moment and can delay a check, above all with the battery saver, or prevent them all if its settings restrict the battery use of the application.",
    session:
      "A timer of your session (systemd) starts each check, only while you are logged in, the computer is awake and the window is closed. While the window is open, even minimised, the application checks by itself about every hour, and only notifies you if you are using another window: otherwise, the home page tells you. The notification comes from your desktop, which can show it on a locked screen. Turning the checks off removes this timer.",
    accept: "Check in the background",
    decline: "Not now",
  },
  alerts: {
    explained:
      "An alert tells you when its condition becomes true, then again each time it becomes true anew, at most once a day. Prices can be late, and an alert is no investment advice.",
    empty: "No alert yet.",
    add: "New alert",
    create: "Create an alert",
    added: "The alert is added. Alerts lists them all.",
    edit: "Edit the alert",
    delete: "Delete this alert?",
    now: "Now",
    state: "State",
    kinds: {
      price: "Price of an asset",
      day_change: "Change of the day",
      gain: "Gain since purchase",
      value: "Value of the portfolio",
    },
    sides: {
      price: { above: "At or above", below: "At or below" },
      day_change: { above: "Rise of at least", below: "Fall of at least" },
      gain: { above: "Gain of at least", below: "Loss of at least" },
      value: { above: "At or above", below: "At or below" },
    },
    rules: {
      price: {
        above: (price: string) => `price at or above ${price}`,
        below: (price: string) => `price at or below ${price}`,
      },
      day_change: {
        above: (percent: string) => `up ${percent} or more in a day`,
        below: (percent: string) => `down ${percent} or more in a day`,
      },
      gain: {
        above: (percent: string) => `gain of ${percent} or more since purchase`,
        below: (percent: string) => `loss of ${percent} or more since purchase`,
      },
      value: {
        above: (value: string) => `Portfolio worth ${value} or more`,
        below: (value: string) => `Portfolio worth ${value} or less`,
      },
    },
    hints: {
      price:
        "In the currency of the asset. Later splits adjust this price by themselves.",
      day_change:
        "The latest price compared with the one of the previous day that has a price.",
      gain: "The latest price compared with the average cost of the units you hold, in all accounts together and without fees.",
      value:
        "The market value of all holdings, without cash, property or debts.",
    },
    shortHint:
      "For a short sale, the price is compared with the average sale price: it gains when the price falls, and can lose more than 100%.",
    already:
      "The condition is already true: this alert will only tell you after it was false once.",
    adjusted: (price: string) => `Adjusted for splits, entered as ${price}`,
    paused: "Paused",
    active: "Active",
    pause: "Pause",
    resume: "Resume",
    armed: "Not reached: you will be told",
    reached: (date: string) => `Reached since ${date}`,
    reachedNow: "Reached",
    notChecked: (reason: string) => `Cannot be checked: ${reason}`,
    unchecked: {
      nothing_held: () => "nothing is held",
      no_cost: () => "the units held cost nothing",
      no_price: (asset: string) => `${asset} has no price`,
      no_earlier_price: () =>
        "there is no price in the week before the latest one",
      old_price: (asset: string, date: string) =>
        `the latest price of ${asset}, of ${date}, is more than a week old`,
      no_rate: () => "an exchange rate is missing",
      pending_split: (asset: string) =>
        `a split of ${asset} waits for your answer on the home page`,
      split: (asset: string, date: string) =>
        `a price from after the split of ${asset} on ${date} is needed`,
      other_currency: () =>
        "the currency of the asset has changed, enter the price again",
      oversold: (asset: string) =>
        `the transactions of ${asset} must be corrected: they sell or buy back more than possible`,
      overflow: () => "the numbers are too large",
    },
    fired: "Alerts reached",
    told: (date: string, value: string) => `Reached on ${date}: ${value}.`,
    dismiss: "Seen",
    others: (count: number) => `And ${String(count)} more.`,
  },
  /** Things without a market price, and debts. */
  property: {
    explained:
      "Optional. What you own without a market price, and what you owe, count in the net worth of the home page, but not in the net gain or the return.",
    empty: "Nothing yet. Add a home, a savings account or a loan, for example.",
    add: "New property or debt",
    edit: "Edit property or debt",
    owned: "Property",
    owed: "Debts",
    kinds: {
      real_estate: "Real estate",
      savings: "Savings",
      vehicle: "Vehicle",
      other_asset: "Other property",
      mortgage: "Mortgage",
      loan: "Other loan",
      other_debt: "Other debt",
    },
    valueHint:
      "The value at the end of this day. It counts from then on, until the next one you enter.",
    owedHint:
      "What is left to repay at the end of this day, as a positive amount. It counts from then on, until the next one you enter.",
    savingsHint:
      "If you follow this savings account as the cash of an account, do not add it here too: it would count twice.",
    currencyHint: (from: string, to: string) =>
      `The values are not converted: 100 ${from} will become 100 ${to}.`,
    today: "Today",
    of: (date: string) => `Value of ${date}`,
    old: (date: string) => `Value of more than a year ago: ${date}`,
    oldValues: (names: string) => `Values of more than a year ago: ${names}`,
    sold: (date: string) => `Sold or closed since ${date}`,
    repaid: (date: string) => `Repaid since ${date}`,
    noValue: "No value yet",
    update: "Update",
    last: (value: string, date: string) => `Last value: ${value}, ${date}.`,
    replaces: "A value of the same day is replaced.",
    values: "Known values",
    addValue: "New value",
    editValue: "Edit value",
    none: "No value: this counts for nothing.",
    chart: "Evolution",
    beforeFirst: "No value before the first known one",
    nothing: "No value was known yet during this period.",
    end: "Sold or closed…",
    endTitle: "Sold or closed",
    endDebt: "Repaid…",
    endDebtTitle: "Repaid",
    endText:
      "From this day on, it counts for nothing. Its past values stay in the charts.",
    delete: "Delete with all its values?",
    deleteText: (name: string) =>
      `“${name}” and all its values will be deleted, from the past charts too. If you sold or repaid it, close it instead.`,
  },
  /** The simulator of financial independence. */
  fire: {
    title: "Financial independence (FIRE)",
    explained:
      "Estimates when your wealth could pay for your expenses. Everything is in today’s money: inflation is taken off the return.",
    allAccounts: (name: string) =>
      `This simulator is about your whole wealth, not only “${name}”: property and debts belong to no account.`,
    typed:
      "The starting wealth is the one you entered. Leave it empty to use your net worth.",
    startFrom: (amount: string) =>
      `Starting wealth: ${amount}, from your net worth of today.`,
    debts: (amount: string) => `Your debts are taken into account, ${amount}.`,
    debtsAlone: "That includes those for a property that does not count.",
    goods: (amount: string) => `Count property, ${amount}`,
    goodsHint: "What you entered in “Property and debts”, savings included.",
    goodsCounted:
      "All of it is then assumed to earn the return entered. A home you live in earns nothing to withdraw, so the result can be too optimistic.",
    incomplete:
      "The net worth is incomplete, so it cannot be the starting wealth. You can enter one instead.",
    limits:
      "The withdrawal rate goes up to 100%, the return and inflation from −50% to 100%.",
    result: "Estimate",
    needsExpenses:
      "Enter the expenses you would have per year to see the target.",
    fromMonthly: (amount: string) =>
      `Expenses per year: ${amount}, twelve times the monthly expenses entered in “Risk analysis”.`,
    needsSaving:
      "Enter what you save per month, or zero, to see when it could be reached.",
    target: "Target",
    time: "Time left, about",
    date: "Around",
    monthly: "Possible withdrawal per month today",
    already: "Reached already",
    never: "Never under these conditions",
    duration: (years: number, months: number) =>
      [
        years > 0 && `${String(years)} ${years === 1 ? "year" : "years"}`,
        months > 0 && `${String(months)} ${months === 1 ? "month" : "months"}`,
      ]
        .filter((part) => part !== false)
        .join(" and "),
    withReturn: (percent: string) => `Return of ${percent}`,
    otherwise: (percent: string, time: string) =>
      `With a return of ${percent}: ${time.toLowerCase()}.`,
    warnings: [
      "A constant return does not exist: markets rise and fall, and a fall at the wrong time changes everything.",
      "Taxes and social contributions are not counted.",
      "The 4% rule comes from past data of the United States, over 30 years. It promises nothing.",
      "This is an estimate, not advice.",
    ],
    chart: "Evolution of the wealth",
    curves:
      "In today’s money. A curve ends when it reaches the target, or when nothing is left. One that takes more than twice the estimated time is cut.",
  },
  proposal: {
    ask: "Propose a price",
    asking: "Looking for the price…",
    unlinked:
      "To have this price proposed, link the asset to a source: open it in Assets, then Asset settings.",
    proposed: (source: string) => `Proposed price, an estimate: ${source}.`,
    latest: (moment: string) => `latest price, of ${moment}`,
    minute: (moment: string) => `last price at ${moment}, to the minute`,
    five_minutes: (moment: string) =>
      `last price at ${moment}, to five minutes`,
    hour: (moment: string) => `last price at ${moment}, to the hour`,
    day: (date: string) => `closing price of ${date}`,
    converted: (price: string, rate: string, date: string) =>
      `Converted from ${price} with the rate of ${date}: ${rate} dollars for one euro.`,
    beforeSplit: "It is in units of that day, before a later split.",
    prefer: "Prefer the price on your broker’s statement.",
    failed: (reason: string) => `No proposed price. ${reason}`,
    noPrice: "The source has no price for this moment.",
  },
  privacy: {
    hide: "Hide the amounts",
    hint: "On this device, amounts and quantities become dots; percentages and market prices stay. Forms, confirmations, exports and notifications still show your amounts.",
  },
  settings: {
    language: "Language",
    currency: "Displayed currency",
    theme: "Theme",
    system: "System",
    light: "Light",
    dark: "Dark",
  },
  exchange: {
    title: "Other applications",
    explained:
      "A file for a spreadsheet or another application, with your transactions, splits, dividends, interest, cash, property and debts. It holds no price or exchange rate: it does not replace a backup.",
    export: "Export the data",
    format: "Format",
    formats: {
      csv: "CSV, decimal point",
      csv_fr: "CSV, decimal comma (French spreadsheets)",
      json: "JSON",
    },
    exportHint:
      "Anyone who has the file can read it. The format is described in the README of the project.",
    exported: "The file is saved.",
    import: "Import data",
    importHint:
      "A CSV table of a broker or a bank, or a file exported here. You see what it holds before anything is added.",
    imported: (rows: number) =>
      rows === 0
        ? "The accounts and assets were added."
        : rows === 1
          ? "1 row was added."
          : `${String(rows)} rows were added.`,
    linkHint:
      "To follow the prices of the new assets, choose their source in Assets.",
    columns: "What does each column hold?",
    columnsHint:
      "Without the price of one unit, choose the total in “Amount”: the price is then the total divided by the quantity. For a dividend, it is the amount before tax.",
    moreColumns: "Other columns",
    noColumn: "None",
    column: (number: number) => `Column ${String(number)}`,
    examples: (name: string, examples: string) => `${name} (${examples})`,
    table: (rows: number) =>
      rows === 1
        ? "The table has 1 row."
        : `The table has ${String(rows)} rows.`,
    separator: "Separator",
    separators: { ";": "Semicolon", ",": "Comma", "\t": "Tab", "|": "Bar" },
    header: "Names of the columns",
    headers: { yes: "In the file", no: "None" },
    next: "Continue",
    fields: {
      date: "Date",
      time: "Time",
      type: "Type",
      account: "Account",
      asset: "Name of the asset",
      symbol: "Symbol",
      isin: "ISIN",
      quantity: "Quantity",
      price: "Price of one unit",
      amount: "Amount",
      currency: "Currency",
      fee: "Fee",
      fee_currency: "Currency of the fee",
      tax: "Tax withheld",
      note: "Note",
      split_from: "Units before a split",
      split_to: "Units after a split",
      account_currency: "Currency of the account",
      asset_kind: "Type of the asset",
      asset_currency: "Currency of the asset",
      id: "Identifier",
      account_id: "Identifier of the account",
      asset_id: "Identifier of the asset",
      tags: "Tags of the operation",
      asset_tags: "Tags of the asset",
    },
    choose: "To choose",
    dates: "Dates such as 03/04/2024",
    dateOrders: {
      day_first: "Day first (3 April)",
      month_first: "Month first (4 March)",
    },
    numbers: "Numbers such as 1,234",
    decimalSigns: {
      comma: "Decimal comma: a little more than one",
      point: "Decimal point: more than a thousand",
    },
    defaultKind: "Rows without a type",
    intoAccount: "Account of the rows without one",
    newAccount: "New account",
    accountName: "Name of the new account",
    defaultCurrency: "Amounts without a currency",
    totalWithFee: "The amount of a purchase or sale",
    totals: { without: "Does not count the fee", with: "Counts the fee" },
    assetKind: "Type of the new assets",
    kinds: "Types in the file",
    accounts: "Accounts in the file",
    assets: "Assets in the file",
    found: (name: string, rows: number) =>
      rows === 1 ? `${name} (1 row)` : `${name} (${String(rows)} rows)`,
    kindOf: (name: string) => `Type of ${name}`,
    targets: { new: "Create", leave_out: "Leave out" },
    meanings: {
      buy: "Purchase",
      sell: "Sale",
      trade: "Purchase, or sale if the quantity is negative",
      short_sell: "Short sale",
      buy_back: "Buy back",
      borrow_fee: "Borrowing fee",
      owed_dividend: "Dividend owed to the lender",
      dividend: "Dividend",
      interest: "Interest",
      deposit: "Deposit",
      withdrawal: "Withdrawal",
      transfer: "Deposit, or withdrawal if the amount is negative",
      balance: "Known balance",
      value: "Value of a property or debt",
      split: "Split",
      leave_out: "Leave out",
    },
    rows: "Rows",
    show: "Show",
    all: (rows: number) => `All (${String(rows)})`,
    statuses: {
      add: "To add",
      doubtful: "To check",
      refused: "Refused",
      duplicate: "Probably already there",
      present: "Already there",
      different: "Already there, different",
      left_out: "Left out",
    },
    status: (name: string, rows: number) => `${name} (${String(rows)})`,
    explanations: {
      duplicate: "The same entry is already in the portfolio.",
      different: "The portfolio keeps its own version.",
    },
    addDoubtful: "Also add the rows to check",
    line: "Row",
    addLine: (number: number) => `Add row ${String(number)}`,
    content: "Content",
    result: "Result",
    causes: {
      missing: (field: string) => `${field}: nothing is there.`,
      invalid: (field: string) => `${field}: this cannot be used.`,
      ambiguous: (field: string) => `${field}: this can be read in two ways.`,
      sign: (field: string) => `${field}: the sign does not fit the type.`,
      above_hundred: "A fall or a loss cannot be more than 100%.",
      tax_above_gross: () => "The tax is more than the amount.",
      too_large: () => "The numbers are too large.",
      too_many_cells: () => "This row has more cells than there are columns.",
      repeated_id: () => "An earlier row has the same identifier.",
      day_taken: () => "There is already another one on this day.",
      oversell: () =>
        "More units would be sold than the account holds on that day or later.",
      over_buy_back: () =>
        "More units would be bought back than the account sold short, on that day or later.",
      held_and_short: () =>
        "The account would both hold this asset and have units of it sold short.",
      mismatch: () =>
        "The amount is not the quantity times the price. Check the columns, the currency and the numbers.",
      unused: (field: string) =>
        `${field}: this type of entry cannot record it.`,
      future: () => "The date is in the future.",
      similar: () =>
        "The portfolio already has a very similar entry, with another date or price.",
    },
    creates: (accounts: number, assets: number) =>
      `New accounts: ${String(accounts)}. New assets: ${String(assets)}.`,
    run: (rows: number) =>
      rows === 1 ? "Add 1 row" : `Add ${String(rows)} rows`,
    runNew: "Add the accounts and assets",
    nothing: "There is nothing to add.",
    deletedReturns:
      "What you deleted since the export comes back, unless you clear its row.",
    allOrNothing: "If anything fails, nothing is added.",
  },
  backup: {
    title: "Backup",
    export: "Export a backup",
    import: "Import a backup",
    exportHint:
      "A backup file holds your whole portfolio, including deleted entries.",
    importHint:
      "Importing a backup replaces the whole portfolio. You first see what it contains.",
    exported: "The backup is saved.",
    notChosen: "No file was chosen. Nothing was changed.",
    automatic: "Automatic backups",
    automaticHint:
      "Made on this device before each import, merge or restoration, and before an update changes the format of the data. 10 are kept: the latest ones, always with the last 2 of each reason. They disappear with the data of the application: also export a backup and keep it elsewhere.",
    reason: "Reason",
    restore: "Restore",
    confirm: "Replace the portfolio?",
    current: "Current portfolio",
    replacement: "Backup",
    lastChange: "Last change",
    unreadable: "It can’t be read.",
    confirmText:
      "The backup replaces everything. The current portfolio is first added to the automatic backups.",
    confirmUnreadable:
      "The backup replaces everything. The unreadable file is first copied to the backups folder of the application.",
    replace: "Replace",
    demo: "Backups are not available in the demo: its data is fictitious and is not saved.",
    chooseFile: "Choose the file",
    withoutPassword: "Without a password, anyone who has the file can read it.",
    withPassword:
      "The file is encrypted. If you lose the password, nobody can recover the content.",
    unlock: "Backup with a password",
    unlockHint:
      "Enter the password chosen for this backup. If it is lost, the backup can’t be opened.",
    open: "Open",
    copy: (name: string) => `Copy the data of ${name}`,
    reasons: {
      "before-restore": "Before a backup was restored",
      "before-update": "Before an update",
      "before-merge": "Before a merge",
      "before-import": "Before an import of data",
    },
  },
  sync: {
    title: "Synchronisation",
    demo: "The demo is never synchronised.",
    hint: "Keep the same portfolio on your phone and your computer, over your own wifi. The data goes directly from one device to the other, encrypted: no server, no account. Pair them once, then one button is enough.",
    device: "Device",
    last: "Last synchronisation",
    never: "Never",
    start: "Synchronise",
    with: (device: string) => `Synchronise with ${device}`,
    keepOpen:
      "Both devices must be on the same wifi with the application open, and in front on a phone.",
    unreachable:
      "Your other devices can’t start a synchronisation with this one.",
    rename: "Rename this device",
    forget: "Forget this device?",
    forgetLabel: "Forget",
    forgetText: (device: string) =>
      `“${device}” will no longer have access to this one. What it already received stays on it. To synchronise again, pair both devices again.`,
    pair: "Pair a device",
    pairHint:
      "On the other device, on the same wifi, open Settings > Synchronisation > Pair a device. Then scan its QR code with a phone, or type the written code of one of them into the other, whichever is easier.",
    scan: "Scan the code of the other device",
    scanHint: "Place the QR code that the other device shows inside the frame.",
    camera: "Picture of the camera",
    foreignCode:
      "This QR code does not come from this application. Aim at the one the other device shows in Pair a device.",
    qr: "QR code of this device, to scan with the other one",
    code: "Code of this device, valid for 10 minutes",
    newCode: "Show a new code",
    address:
      "Address of this device, to change if the other one does not find it",
    otherCode: "Or the written code that the other device shows",
    enter: "Pair",
    otherVersion:
      "Another device tried with a version that does not match. Install the same version of the application on both.",
    paired: (device: string) => `Paired with ${device}`,
    pairedText: "Both devices now recognise each other.",
    pairedMerge:
      "Synchronising brings together what each one contains. If both portfolios were started separately, accounts and assets with the same name will be there twice: rather import a backup of one device into the other first.",
    notYours:
      "If this device is not yours, forget it in Settings > Synchronisation.",
    now: "Synchronise now",
    later: "Later",
    running: (device: string) => `Synchronising with ${device}.`,
    asked: (device: string) => `${device} is synchronising with this device.`,
    steps: {
      connecting: "Connecting…",
      searching: "Searching for it on the network…",
      preparing: "Preparing the data…",
      exchanging: "Sending and receiving…",
      merging: "Merging…",
    },
    done: (device: string) => `Synchronised with ${device}`,
    changed: (counts: string) => `Received on this device: ${counts}.`,
    onlyPrices: "Only automatic prices and rates were received.",
    nothing: "This device already had everything.",
    problems: (count: number) =>
      count > 1
        ? `${String(count)} points to correct are in the details.`
        : "One point to correct is in the details.",
    sameTags: "Some tags have the same name: join them in Settings.",
    failed: (device: string) => `Synchronisation with ${device} stopped.`,
    received:
      "Here is what this device received. To undo it, restore the automatic backup “Before a merge” of this moment. The next synchronisation would bring it back: first correct on the other device what you do not want.",
    lookalikes: (names: string) =>
      `These exist as two separate entries, probably because the two portfolios were started separately: ${names}. They can count twice. Keep one of each and delete the other, or undo the synchronisation and import a backup of one device into the other.`,
  },
  merge: {
    file: "Merge a backup",
    other: (name: string) => `Merge the data of ${name}`,
    hint: "Merging a backup keeps this portfolio and adds what the other device or application has. If both changed the same entry, the latest change wins. You first see what changes.",
    title: "Merge this backup?",
    confirm: "Merge",
    comparing: "Comparing…",
    text: "For each entry, the latest change wins, deletions included. The current portfolio is first added to the automatic backups. The backup itself does not change: to have the same on both sides, also merge the other way.",
    nothing: "Nothing to merge: this portfolio already has everything.",
    done: "The backup is merged",
    doneText:
      "This is what changed. To go back, restore the last automatic backup.",
    ahead: (time: string) =>
      `The last change of this backup is dated ${time}, which is still to come on this device. One of the two clocks is wrong, so the change that wins may not be the latest one. Check the date and time of both devices.`,
    lookalikes: (names: string) =>
      `Both sides have these as separate entries, probably because the two portfolios were started separately: ${names}. They will stay separate, and may count twice. If you want one portfolio, cancel, and import a backup of one device on the other instead.`,
    sameTags: (names: string) =>
      `These tags have the same name but stay separate: ${names}. You can join them in Settings.`,
    counts: {
      account: "Accounts",
      asset: "Assets",
      transaction: "Transactions",
      income: "Dividends and interest",
      cash: "Cash",
      item: "Property and debts",
      item_value: "Values of property and debts",
      split: "Splits",
      price: "Prices entered by hand",
      rate: "Exchange rates entered by hand",
      link: "Links to a source",
      answer: "Ignored splits, answers about dividends",
      alert: "Alerts",
      watched: "Assets followed",
      tag: "Tags",
      tagged: "Tags on assets, transactions and income",
      note: "Notes on accounts and assets",
      fetched: "Automatic prices, rates and events",
    },
    counted: {
      added: (count: number) => `${String(count)} added`,
      replaced: (count: number) => `${String(count)} replaced`,
      deleted: (count: number) => `${String(count)} deleted`,
      brought_back: (count: number) =>
        `${String(count)} deleted on one side but kept`,
    },
    changes: "Replaced, deleted or kept",
    kinds: {
      account: "Account",
      asset: "Asset",
      transaction: "Transaction",
      income: "Income",
      cash: "Cash",
      item: "Property or debt",
      item_value: "Value",
      split: "Split",
      price: "Price",
      rate: "Exchange rate",
      link: "Link to a source",
      alert: "Alert",
      tag: "Tag",
      note: "Note",
    },
    effects: {
      added: "Added",
      replaced: "Replaced",
      deleted: "Deleted on the other side",
      brought_back:
        "Deleted on one side, but changed later or still used on the other: it stays",
    },
    instead: (now: string, before: string) => `${now} instead of ${before}`,
    none: "nothing",
    source: "Source",
    problems: "To correct",
    problemsAfter: "To correct after the merge",
    twoBalances: (account: string, currency: string, date: string) =>
      `“${account}” has two different known balances in ${currency} on ${date}. Correct or delete one of them in Accounts.`,
    heldAndShort: (asset: string, account: string, date: string) =>
      `On ${date}, “${account}” would both hold ${asset} and have units of it sold short. Correct or delete one of these transactions.`,
    twoSplits: (asset: string, first: string, second: string) =>
      `${asset} has the same split on ${first} and on ${second}. If it is one split entered twice, delete one of them.`,
    twoCurrencies: (asset: string) =>
      `The currency of ${asset} was changed on one side only. Its automatic prices are those of the other side, in the currency before, and its results are wrong: check its currency, then choose its price source again.`,
    twice: {
      transaction: (account: string, count: number) =>
        `“${account}”: ${String(count)} ${count > 1 ? "transactions were" : "transaction was"} entered on each side, exactly alike, and count twice. Delete what is there twice.`,
      income: (account: string, count: number) =>
        `“${account}”: ${String(count)} ${count > 1 ? "dividends or interest payments were" : "dividend or interest payment was"} entered on each side, exactly alike, and count twice. Delete what is there twice.`,
      cash: (account: string, count: number) =>
        `“${account}”: ${String(count)} ${count > 1 ? "deposits or withdrawals were" : "deposit or withdrawal was"} entered on each side, exactly alike, and count twice. Delete what is there twice.`,
    },
  },
  errors: {
    title: "The portfolio cannot be opened",
    unexpected: "Something unexpected went wrong. Nothing was changed.",
    field: {
      invalid: (field: string) => `${field}: this value is not valid.`,
      ambiguous_number: (field: string) =>
        `${field}: this number can be read in several ways. Use one decimal separator, and nothing but spaces between thousands, for example 1234.5 or 1\u202f234.5.`,
      not_positive: (field: string) => `${field}: enter more than zero.`,
      negative: (field: string) => `${field}: enter zero or more.`,
    },
    oversell: (asset: string, account: string, date: string) =>
      `On ${date}, more ${asset} would be sold than “${account}” holds. Add the purchase or split that is missing, or correct or delete a sale.`,
    over_buy_back: (asset: string, account: string, date: string) =>
      `On ${date}, more ${asset} would be bought back than “${account}” sold short. Add the short sale or split that is missing, or correct or delete a buy back.`,
    buy_while_short: (asset: string, account: string, date: string) =>
      `On ${date}, ${asset} is sold short in “${account}”. To give these units back, choose “Buy back”. A purchase is possible only once everything is bought back.`,
    short_while_held: (asset: string, account: string, date: string) =>
      `On ${date}, “${account}” already holds ${asset}. To sell what you hold, choose “Sale”. A short sale is possible only once everything is sold.`,
    partlySaved: {
      records: {
        account: "The account is saved",
        asset: "The asset is saved",
        transaction: "The transaction is saved",
        income: "The income is saved",
      },
      parts: { tags: "its tags", note: "its note" },
      tagGone:
        "One of the tags you chose was deleted meanwhile: remove it, then type its name if you want to create it again.",
      text: (record: string, missing: string[]) =>
        `${record}, but not ${missing.join(" or ")}. You can save again.`,
    },
    missingData: "Prices or exchange rates are missing.",
    notFound: "This item no longer exists.",
    accountInUse:
      "This account has transactions, dividends, interest or cash. Delete them first.",
    assetInUse:
      "This asset has transactions, dividends or interest. Delete them first.",
    dateTaken: (date: string) => `There is already a split on ${date}.`,
    balanceTaken: (date: string) =>
      `This account already has a known balance in this currency on ${date}. Edit it instead.`,
    twoBalances: (date: string) =>
      `Two different cash balances are known on ${date}. Correct or delete one of them in the accounts.`,
    malformedTable: (line: string) =>
      `This file cannot be read as a table from line ${line}: a quote or a row may be missing its end.`,
    listingCurrency: (currency: string) =>
      `The prices of this source are in ${currency}, not in the currency of the asset. Choose another listing.`,
    clocksDiffer: (minutes: number, isAhead: boolean) =>
      `The clock of the other device is ${String(minutes)} minutes ${isAhead ? "ahead of" : "behind"} this one, so the latest change could lose. Set date and time to automatic on both, then try again. Nothing changed.`,
    simple: {
      offline:
        "The source can’t be reached. Check the internet connection. The known prices are still used.",
      throttled:
        "The source received too many requests. Try again in a few minutes.",
      source_unavailable: "The source has a problem. Try again later.",
      source_changed:
        "The source answered in an unexpected way: its format may have changed. No price was recorded.",
      listing_not_found:
        "The source does not know this symbol any more. Change the source of the asset.",
      price_too_old:
        "The source only gives the prices of the last year for this asset.",
      in_future: "This moment is still to come.",
      no_rate: "The exchange rate of that day is missing.",
      no_browser: "No browser could be opened.",
      no_prices: "The source has no recent price for this asset.",
      empty_name: "Enter a name.",
      invalid_tag:
        "The name of a tag has at most 60 characters and no semicolon.",
      tag_name_taken: "Another tag already has this name.",
      too_many_tags:
        "There are too many tags: at most 1,000, and 100 on one entry.",
      note_too_long: "This note is longer than 2,000 characters.",
      invalid_period: "The period ends before it starts.",
      tax_above_gross: "The tax withheld is more than the gross amount.",
      overflow: "These numbers are too large to calculate with.",
      currency_in_use: "This asset has recorded amounts.",
      currency_linked:
        "Unlink this asset from its source first: its prices come in that currency.",
      newer_schema:
        "The data was written by a newer version of the application. Update the application to open it. The file was not changed.",
      corrupt:
        "The data file is damaged or is not a portfolio. It was not changed: restore a backup, or move the file elsewhere to start again.",
      store_unavailable:
        "The data file cannot be read or created. Check the free disk space and the access rights of the application's data folder.",
      database: "The data could not be read or saved. Nothing was changed.",
      demo: "This is not available in the demo.",
      not_a_backup: "This file is not a backup of a portfolio.",
      backup_newer:
        "This backup comes from a newer version of the application. Update the application to import it.",
      backup_damaged:
        "This backup is damaged or holds inconsistent data. It can’t be imported.",
      backup_too_large: "This file is too large to be a backup of a portfolio.",
      backup_too_costly:
        "The password of this backup needs more memory to check than a phone can spare. Export it again from this application.",
      password_needed: "This backup needs a password.",
      wrong_password: "This password is not the right one.",
      id_taken:
        "Another entry has the same identifier. Close this window and enter it again.",
      same_cash:
        "Choose another account or another currency for the money received.",
      later_values:
        "A later value would count again. Choose a later day, or delete that value first.",
      passwords_differ: "The two passwords are not the same.",
      file_unreadable:
        "The file can’t be read. Check that it still exists, and that there is free space on this device.",
      not_a_table:
        "This file is neither a text table (CSV) nor an export of this application. Save a spreadsheet as CSV first.",
      table_too_large:
        "This file is too large. It can have at most 50,000 rows, 2 million cells and 20 MB.",
      export_newer:
        "This file comes from a newer version of the application. Update the application to import it.",
      outdated:
        "The portfolio or the choices changed meanwhile. Check the rows again.",
      no_date_column: "Choose the column of the date.",
      other_interrupted:
        "The other application was stopped in the middle of a change. Open it once so that it repairs its data, then try again.",
      checks_not_scheduled:
        "The system did not accept the change: the checks while the application is closed are not set up. Alerts are still checked while it is open.",
      file_not_written:
        "The file could not be saved. Choose another folder, or check the free space.",
      no_network:
        "This device has no usable local network. Connect it to your wifi. A network with IPv6 only does not work.",
      ports_taken:
        "The network ports of the synchronisation are taken on this device. Close the other instance of the application, then try again.",
      device_not_found:
        "The other device does not answer. Check that both are on the same wifi, not a guest network, and that the application is open on it. A firewall can block one direction: try again from the other device. If it still fails, update the application on both, or pair them again: the other one may have forgotten this one.",
      code_refused:
        "The other device refused this code. It may have expired: type the one it shows now.",
      code_incomplete: "This code is not complete.",
      code_mistyped:
        "This code has a typing mistake. Compare it with the one shown.",
      camera_refused:
        "The camera is not allowed. Type the written code of the other device, or allow the camera for this application in the settings of Android.",
      camera_missing:
        "No camera was found. Type the written code of the other device.",
      camera_failed:
        "The camera does not answer, perhaps because another application uses it. Try again, or type the written code of the other device.",
      not_a_code: "This is not a pairing code.",
      code_other_version:
        "This code comes from another version. Install the same version of the application on both devices.",
      same_device:
        "This is the code of this device. Type it into the other one, or type here the code the other one shows.",
      pairing_expired: "The code has expired.",
      pairing_attempts:
        "Too many wrong codes were tried, so this one is no longer valid.",
      pairing_interrupted: "The connection was interrupted during the pairing.",
      device_forgotten:
        "The other device no longer recognises this one. Pair them again.",
      sync_busy: "A synchronisation is already under way on this device.",
      peer_busy: "The other device is busy. Try again in a moment.",
      peer_stopped:
        "It was stopped on the other device. Nothing changed on this one.",
      sync_cancelled: "Cancelled. Nothing changed on this device.",
      sync_interrupted:
        "The connection was interrupted. Nothing changed on this device. Try again: that also completes the other one.",
      update_this_device:
        "The application on this device is older. Update it, then try again. Nothing changed.",
      update_other_device:
        "The application on the other device is older. Update it there, then try again. Nothing changed.",
      update_both_devices:
        "The two versions of the application do not match. Update both, then try again. Nothing changed.",
      peer_data:
        "What the other device sent can’t be used. Nothing changed on this one.",
      replaced_meanwhile:
        "A backup was restored during the synchronisation, so nothing was merged on this device. Try again.",
      sync_failed:
        "The synchronisation failed. Nothing changed on this device.",
    },
  },
};

export type Messages = typeof en;
