/** English texts. Their type is the dictionary every other language must fill completely. */
export const en = {
  nav: {
    label: "Sections",
    transactions: "Transactions",
    assets: "Assets",
    accounts: "Accounts",
    settings: "Settings",
  },
  actions: {
    add: "Add",
    edit: "Edit",
    delete: "Delete",
    save: "Save",
    cancel: "Cancel",
    retry: "Try again",
    of: (action: string, name: string) => `${action}: ${name}`,
  },
  loading: "Loading…",
  fields: {
    account: "Account",
    asset: "Asset",
    amount: "Amount",
    currency: "Currency",
    date: "Date",
    fee: "Fee",
    kind: "Type",
    name: "Name",
    note: "Note",
    quantity: "Quantity",
    symbol: "Symbol",
    transaction: "Transaction",
    unit_price: "Unit price",
  },
  withUnit: (field: string, unit: string) => `${field} (${unit})`,
  optional: (field: string) => `${field} (optional)`,
  accounts: {
    empty: "No account yet. An account is a place where you hold assets.",
    add: "New account",
    edit: "Edit account",
    delete: "Delete account?",
    deleteText: (name: string) => `“${name}” will be deleted.`,
  },
  assets: {
    empty: "No asset yet. Add the shares, funds or coins you hold.",
    add: "New asset",
    edit: "Edit asset",
    delete: "Delete asset?",
    deleteText: (name: string) =>
      `“${name}” will be deleted with its splits and prices.`,
    currency: "Change the currency?",
    currencyText: (from: string, to: string) =>
      `This asset has transactions or prices. Their amounts will not be converted: 100 ${from} will become 100 ${to}.`,
    currencyConfirm: "Change the currency",
    kinds: {
      stock: "Share",
      etf: "ETF",
      crypto: "Cryptocurrency",
      other: "Other",
    },
  },
  transactions: {
    empty: "No transaction yet.",
    needs: "Add an account and an asset first.",
    add: "New transaction",
    edit: "Edit transaction",
    delete: "Delete transaction?",
    deleteText: (kind: string, quantity: string, asset: string, date: string) =>
      `${kind}, ${quantity} × ${asset}, ${date}`,
    kinds: { buy: "Purchase", sell: "Sale" },
    hint: "Enter the price and the quantity as they were on that day, even if a split followed.",
  },
  settings: {
    language: "Language",
    theme: "Theme",
    system: "System",
    light: "Light",
    dark: "Dark",
  },
  errors: {
    title: "The portfolio cannot be opened",
    unexpected: "Something unexpected went wrong. Nothing was changed.",
    field: {
      invalid: (field: string) => `${field}: this value is not valid.`,
      ambiguous_number: (field: string) =>
        `${field}: this number can be read in several ways. Use one decimal separator and no thousands separator, for example 1234.5.`,
      not_positive: (field: string) => `${field}: enter more than zero.`,
      negative: (field: string) => `${field}: enter zero or more.`,
    },
    oversell: (asset: string, account: string, date: string) =>
      `On ${date}, more ${asset} would be sold than “${account}” holds.`,
    missingData: "Prices or exchange rates are missing.",
    notFound: "This item no longer exists.",
    accountInUse: "This account has transactions. Delete them first.",
    assetInUse: "This asset has transactions. Delete them first.",
    dateTaken: (date: string) => `There is already a split on ${date}.`,
    simple: {
      empty_name: "Enter a name.",
      invalid_period: "The period ends before it starts.",
      overflow: "These numbers are too large to calculate with.",
      currency_in_use: "This asset has recorded amounts.",
      newer_schema:
        "The data was written by a newer version of the application. Update the application to open it. The file was not changed.",
      corrupt:
        "The data file is damaged or is not a portfolio. It was not changed: restore a backup, or move the file elsewhere to start again.",
      store_unavailable:
        "The data file cannot be read or created. Check the free disk space and the access rights of the application's data folder.",
      database: "The data could not be read or saved. Nothing was changed.",
    },
  },
};

export type Messages = typeof en;
