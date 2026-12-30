import type { Messages } from "./en";

export const fr: Messages = {
  nav: {
    label: "Rubriques",
    overview: "Accueil",
    transactions: "Opérations",
    assets: "Actifs",
    accounts: "Comptes",
    analysis: "Analyse",
    alerts: "Alertes",
    property: "Biens et dettes",
    rates: "Taux de change",
    settings: "Réglages",
    more: "Plus",
    others: "Autres rubriques",
  },
  actions: {
    add: "Ajouter",
    edit: "Modifier",
    delete: "Supprimer",
    save: "Enregistrer",
    cancel: "Annuler",
    retry: "Réessayer",
    back: "Retour",
    details: "Détails",
    close: "Fermer",
    of: (action, name) => `${action} : ${name}`,
  },
  adding: {
    title: "Que voulez-vous ajouter ?",
    rare: "Moins courant",
    kinds: {
      buy: "Un achat",
      sell: "Une vente",
      income: "Un dividende ou des intérêts",
      cash: "Un mouvement d’espèces",
      item: "Un bien ou une dette",
      short_sell: "Une vente à découvert",
      buy_back: "Un rachat à découvert",
      cost: "Des frais d’emprunt ou un dividende dû",
      asset: "Un actif",
      account: "Un compte",
      import: "Un fichier à importer",
    },
    early: "Après une vente à découvert",
    needsAccount:
      "Une opération demande d’abord un compte : son formulaire s’ouvre avant celui de votre choix.",
    needsAsset:
      "Un achat ou une vente demande d’abord un actif : son formulaire s’ouvre avant.",
  },
  mood: {
    title: "Humeur du marché",
    stocks: "Actions : le VIX",
    close: (value, day) => `${value} à la clôture du ${day}.`,
    place: (percent, others) =>
      `Plus élevé que ${percent} des ${String(others)} autres jours de bourse de l’année écoulée.`,
    meaning:
      "Le VIX dit quels mouvements les prix des options prévoient pour le S&P 500, les grandes entreprises américaines, sur les 30 prochains jours. Élevé veut dire nerveux, pas « vendre » ; bas veut dire calme, pas « acheter ». Source : Yahoo Finance.",
    explanation: "Ce que disent ces chiffres",
    coins: "Cryptomonnaies : Fear & Greed",
    value: (value, sentiment) =>
      sentiment ? `${value} sur 100 : ${sentiment}.` : `${value} sur 100.`,
    updated: (time) => `Valeur du ${time}.`,
    sentiments: {
      extreme_fear: "peur extrême",
      fear: "peur",
      neutral: "neutre",
      greed: "avidité",
      extreme_greed: "avidité extrême",
    },
    coinMeaning:
      "Indice de CoinGecko, de 0 à 100. « Peur » (fear) et « avidité » (greed) sont les mots de la source : ils décrivent, et ne conseillent ni d’acheter ni de vendre.",
    link: "Ouvrir le Fear & Greed de CNN",
    linkHint:
      "Pour la bourse. S’ouvre dans votre navigateur, hors de l’application.",
    failed: "La dernière valeur n’a pas pu être obtenue.",
    ask: "Demander les dernières valeurs",
    choice: "Afficher l’humeur du marché dans Analyse",
    choices: { on: "Oui", off: "Non" },
    privacy:
      "Si l’humeur du marché est affichée, ouvrir Analyse demande le VIX à Yahoo Finance et l’indice Fear & Greed à CoinGecko, au plus toutes les 6 heures, ou seulement à la demande si la mise à jour ci-dessus est désactivée. Ces demandes sont les mêmes pour tout le monde. Le lien vers CNN ouvre votre navigateur : l’application elle-même ne contacte jamais ce site.",
  },
  allocation: {
    title: "Répartition",
    hint: (day) => `Aux cours du ${day}, quelle que soit la période choisie.`,
    grouping: "Regrouper par",
    groupings: {
      asset: "Actif",
      kind: "Type",
      account: "Compte",
      currency: "Devise",
      tag: "Étiquette",
    },
    base: "De quoi",
    bases: { holdings: "Positions", net_worth: "Patrimoine net" },
    currencies: { EUR: "Euro", USD: "Dollar américain" },
    untagged: "Sans étiquette",
    tagHint:
      "Un actif avec plusieurs étiquettes compte en entier dans chacune : le total des parts peut dépasser 100 %. La carte n’est donc pas dessinée.",
    currencyHint:
      "La devise est celle du cours, pas de ce qu’un fonds contient : un ETF monde coté en euros compte en euros.",
    accountHint:
      "Ouvrir un compte montre ses transactions, et en fait le compte affiché partout.",
    others: (count) => `Autres (${String(count)})`,
    showAll: (count) => `Afficher les ${String(count)}`,
    showLess: "Afficher moins",
    noShare: "sans part",
    empty: "Rien à répartir : aucune unité n’est détenue.",
    emptyWorth: "Rien à répartir : ni unités, ni espèces, ni biens.",
    leftOut: (names) =>
      `Laissés de côté, car leur valeur n’est pas connue : ${names}. Les totaux et les parts sont incomplets.`,
    openAccount: "Voir les transactions de ce compte",
    apart: "Total et ce qui n’a pas de part",
    apartHint:
      "Les parts ne concernent que ce qui est possédé. Ce qui est dû est indiqué ici, pour que la dernière ligne soit le total de l’accueil.",
    counted: "Total réparti",
    shortOf: (asset, account) => `${asset}, vendu à découvert (${account})`,
    buyBack: (cost) => `Gain ou perte. Coût du rachat : ${cost}`,
    overdrawn: "Espèces négatives",
    map: "Carte",
    mapLabel: "Carte des parts",
    mapHint:
      "La surface d’un rectangle est sa valeur, sa couleur le rendement depuis l’achat. Touchez-en un, ou utilisez les flèches du clavier, pour le lire.",
    noReturn: "sans rendement connu",
    returnOf: (percent) => `${percent} depuis l’achat`,
    steps: {
      "loss-2": "−10 % ou moins",
      "loss-1": "sous 0",
      flat: "0 ou aucun",
      "gain-1": "au-dessus de 0",
      "gain-2": "+10 % ou plus",
    },
  },
  ranking: {
    title: "Meilleurs et moins bons actifs",
    sharedPeriod:
      "La période est commune : la changer ici change aussi celle de l’accueil et de la comparaison avec un indice, et inversement.",
    order: "Classer par",
    orders: { byGain: "Gain net", byReturn: "Rendement" },
    best: "Meilleurs",
    worst: "Moins bons",
    short: "avec vente à découvert",
    noBest: {
      byGain: "Aucun actif en gain.",
      byReturn: "Aucun actif au rendement positif.",
    },
    noWorst: {
      byGain: "Aucun actif en perte.",
      byReturn: "Aucun actif au rendement négatif.",
    },
    empty: "Aucun actif n’était détenu pendant cette période.",
    others: (count, names) =>
      `Entre les deux listes : ${String(count)} (${names}).`,
    withoutReturn: (names) =>
      `Sans rendement, car aucun capital n’était investi pendant la période : ${names}.`,
    leftOut:
      "Non classés, car leur résultat n’est pas connu. Le gain net est incomplet.",
    sum: (count) => `Actifs au résultat connu (${String(count)})`,
    interest: "Intérêts des comptes",
  },
  streaks: {
    title: "Mois de suite avec un achat",
    hint: "Jusqu’à aujourd’hui, quelle que soit la période choisie. Un mois compte dès son premier achat, ou quand ses achats atteignent votre objectif, sans les frais. Les ventes à découvert et leurs rachats ne comptent pas.",
    current: "Série actuelle",
    longest: "Plus longue série",
    months: (count) => `${String(count)} mois`,
    range: (first, last) => `${first} à ${last}`,
    lastMonths: "12 derniers mois",
    none: "aucun achat",
    purchases: (count, sum) =>
      count === 1 ? `1 achat, ${sum}` : `${String(count)} achats, ${sum}`,
    unknown: "montant inconnu",
    counts: "compte",
    countsNot: "ne compte pas",
    running: "en cours, ne compte pas encore",
    empty: "Aucun achat pour l’instant.",
    incomplete:
      "Un taux de change manque : certains montants sont inconnus, et un mois peut manquer aux séries.",
  },
  unsaved: {
    title: "Abandonner votre saisie ?",
    text: "Elle n’a pas été enregistrée.",
    stay: "Continuer la saisie",
    leave: "Abandonner",
  },
  noteLength: (length, most) =>
    `${length.toLocaleString("fr")} sur ${most.toLocaleString("fr")} caractères`,
  filters: {
    search: "Rechercher",
    searchHint: "Actif ou note",
    open: "Filtrer",
    openActive: (count) =>
      count === 1
        ? "Filtrer, 1 filtre actif"
        : `Filtrer, ${String(count)} filtres actifs`,
    searched: (text) => `Texte : ${text}`,
    anyAsset: "Tous les actifs",
    tag: "Étiquette",
    anyTag: "Avec ou sans",
    anotherTag: "En ajouter une autre",
    tagHint:
      "Les étiquettes d’un actif comptent pour ses opérations. Avec plusieurs étiquettes, seul ce qui les a toutes est montré. Les espèces n’ont pas d’étiquettes ; elles sont dans Comptes.",
    active: "Filtres actifs",
    remove: (name) => `Enlever le filtre ${name}`,
    clear: "Enlever tous les filtres",
    count: (shown, total) =>
      `${shown.toLocaleString("fr")} sur ${total.toLocaleString("fr")} opérations montrées`,
    nothing: "Aucune opération ne correspond à ces filtres.",
    gone: "Votre modification est enregistrée, mais l’opération ne correspond plus à ces filtres.",
  },
  tags: {
    title: "Étiquettes",
    hint: "Saisissez un nom, puis Entrée. Une nouvelle étiquette est créée à l’enregistrement.",
    choose: "Choisir une étiquette",
    create: (name) => `Créer « ${name} »`,
    remove: (name) => `Retirer l’étiquette ${name}`,
    added: (name) => `${name} ajoutée`,
    removed: (name) => `${name} retirée`,
    found: (count) => `${String(count)} choix`,
    more: (count) =>
      `Encore ${String(count)} : saisissez une partie du nom pour les trouver.`,
    nothing: "Pas d’autre étiquette. Saisissez un nom pour en créer une.",
    explained:
      "Les étiquettes classent vos actifs, transactions et revenus à votre façon. Elles ne changent aucun chiffre. Créez-les dans le formulaire d’un actif, d’une transaction ou d’un revenu.",
    empty: "Aucune étiquette pour l’instant.",
    uses: (assets, transactions, incomes) => {
      const parts = [
        [assets, "actif", "actifs"],
        [transactions, "transaction", "transactions"],
        [incomes, "revenu", "revenus"],
      ] as const;
      const used = parts
        .filter(([count]) => count > 0)
        .map(
          ([count, one, many]) => `${String(count)} ${count > 1 ? many : one}`,
        );
      return used.length > 0 ? used.join(", ") : "Inutilisée";
    },
    rename: "Renommer",
    renameTitle: "Renommer l’étiquette",
    join: "Réunir…",
    joinTitle: (name) => `Réunir ${name} avec une autre étiquette`,
    joinWith: "Étiquette à garder",
    joinText: (from, into) =>
      `Tout ce qui porte ${from} portera ${into}, et ${from} sera supprimée.`,
    joinConfirm: "Réunir",
    delete: "Supprimer l’étiquette ?",
    deleteText: (name, uses) =>
      `${name}. ${uses}. L’étiquette en est retirée ; ils restent.`,
    deleteUnused: (name) => `${name}. Rien ne la porte.`,
    same: (name, count) =>
      `${String(count)} étiquettes portent le nom ${name}, sans doute parce que chaque appareil en a créé une.`,
    joinSame: (name) => `Réunir : ${name}`,
    joinSameTitle: (name) => `Réunir les étiquettes ${name}`,
    joinSameText: (name) =>
      `Tout ce qui porte l’une de ces étiquettes en portera une seule, ${name}. Les autres seront supprimées.`,
  },
  pages: {
    previous: "Précédent",
    next: "Suivant",
    range: (from, to, count) =>
      `${String(from)} à ${String(to)} sur ${String(count)}`,
  },
  loading: "Chargement…",
  demo: "Démo : données fictives, rien n’est enregistré",
  fields: {
    account: "Compte",
    amount: "Montant",
    annual_return: "Rendement par an, avant inflation",
    asset: "Actif",
    condition: "Condition",
    crypto: "Cryptomonnaies",
    currency: "Devise",
    date: "Date",
    denominator: "Unités avant",
    expenses: "Dépenses par an une fois indépendant",
    fee: "Frais",
    fees: "Frais sur 12 mois",
    gross: "Montant brut",
    inflation: "Inflation par an",
    kind: "Type",
    largest_account: "Plus gros compte",
    largest_asset: "Plus gros actif",
    monthly_expenses: "Dépenses par mois",
    monthly_goal: "Objectif par mois",
    name: "Nom",
    note: "Note",
    numerator: "Unités après",
    other_currency: "Autre devise",
    owed: "Reste dû",
    password: "Mot de passe",
    password_repeated: "Répétez le mot de passe",
    percent: "Pourcentage",
    price: "Cours",
    quantity: "Quantité",
    rate: "Dollars pour un euro",
    received: "Montant reçu",
    reserve: "Réserve de sécurité",
    saving: "Épargne par mois",
    short_sales: "Ventes à découvert",
    start: "Patrimoine de départ",
    symbol: "Symbole",
    tax: "Impôt retenu",
    time: "Heure",
    transaction: "Transaction",
    unit_price: "Prix unitaire",
    value: "Valeur",
    withdrawal_rate: "Taux de retrait par an",
  },
  withUnit: (field, unit) => `${field} (${unit})`,
  optional: (field) => `${field} (facultatif)`,
  accounts: {
    empty:
      "Aucun compte pour l’instant. Un compte est un endroit où vous détenez des actifs.",
    add: "Nouveau compte",
    edit: "Modifier le compte",
    delete: "Supprimer le compte ?",
    deleteText: (name) => `« ${name} » sera supprimé.`,
    all: "Tous les comptes",
    allHint: "Ensemble, avec les biens et les dettes.",
    shown: "Compte affiché",
    shownAs: (name) => `Compte affiché : ${name}`,
    choiceHint:
      "L’accueil, les opérations et l’analyse ne montrent que le compte choisi ici.",
    elsewhereHint:
      "Ce choix s’applique à l’accueil, aux opérations et à l’analyse. La rubrique où vous êtes n’en dépend pas.",
    titleOf: (title, name) => `${title} : ${name}`,
    only: (name) => `Seul le compte « ${name} » est affiché.`,
    noEntry: (name) => `Aucune transaction dans « ${name} ».`,
    savedElsewhere: (saved, shown) =>
      `Enregistré dans « ${saved} ». Cette page ne montre que « ${shown} ».`,
    savedForAll: (shown) =>
      `Enregistré. Les biens et les dettes ne comptent que pour tous les comptes ensemble. Cette page ne montre que « ${shown} ».`,
    showAll: "Afficher tous les comptes",
    showSaved: "Afficher ce compte",
  },
  assetPage: {
    settings: "Réglages de l’actif",
    held: "Ce que vous avez",
    never: "Rien pour l’instant.",
    byAccount: "Voir tous les chiffres, compte par compte",
    incomesAndCosts: "Revenus et coûts",
    addIncome: "Ajouter un dividende",
    noIncome: "Rien pour l’instant.",
    notes: "Étiquettes et note",
    buy: "Acheter",
    sell: "Vendre",
    buyBack: "Racheter",
    watchHint:
      "« Suivre » garde l’actif dans l’accueil avec son cours, sans le détenir.",
  },
  overview: {
    period: "Période",
    periods: {
      month: "Un mois",
      year_to_date: "Année en cours, depuis le 1er janvier",
      year: "Un an",
      five_years: "Cinq ans",
      all: "Tout, depuis la première transaction, le premier revenu ou le premier solde connu",
      custom: "Dates au choix",
    },
    shortPeriods: {
      month: "1 M",
      year_to_date: "Année",
      year: "1 A",
      five_years: "5 A",
      all: "Tout",
      custom: "Dates…",
    },
    start: "Premier jour",
    end: "Dernier jour",
    range: (start, end) => `Du ${start} au ${end}`,
    total: "Portefeuille",
    allFigures: "Voir tous les chiffres",
    figuresOf: (title) => `Tous les chiffres : ${title}`,
    switches: (what, to) => `${what}. Afficher ${to}`,
    inCurrency: { EUR: "en euros", USD: "en dollars" },
    gainsAs: {
      percent: "les gains en pourcentage",
      money: "les gains en argent",
    },
    gainsHint: "Touchez un montant : gains en argent ou en %.",
    since: {
      held: "depuis l’achat",
      short: "depuis la vente à découvert",
      mixed: "depuis l’achat",
    },
    accounts: (count) => `${String(count)} comptes`,
    units: (units, isOne) => `${units} ${isOne ? "unité" : "unités"}`,
    gain: "Gain",
    gainPercent: "Gain en %",
    dividendsToConfirm: (count) =>
      count === 1
        ? "1 dividende à confirmer"
        : `${String(count)} dividendes à confirmer`,
    splitsToDecide: (count) =>
      count === 1
        ? "1 fractionnement attend votre réponse"
        : `${String(count)} fractionnements attendent votre réponse`,
    inAccounts:
      "Cet actif est dans plusieurs comptes. Choisissez-en un pour ses chiffres, son évolution et sa vente.",
    byAccount: "Par compte",
    holdings: "Positions",
    empty: "Rien n’était détenu pendant cette période.",
    marketValue: "Valeur de marché",
    investedCapital: "Capital investi",
    ofPeriod: {
      month: "sur 1 mois",
      year_to_date: "depuis le 1er janvier",
      year: "sur 1 an",
      five_years: "sur 5 ans",
      all: "sur tout l’historique",
      custom: "sur la période",
    },
    netGain: (period) => `Gain net ${period}`,
    returnPercent: (period) => `Rendement ${period}`,
    realisedGain: "Gain réalisé",
    unrealisedGain: "Gain latent (depuis l’achat)",
    unrealisedPercent: "Rendement depuis l’achat",
    assetPart: "Variation de l’actif",
    ratePart: "Effet du taux de change",
    parts: (currency) =>
      `Le gain latent est ce que l’actif a gagné en ${currency}, converti au taux du dernier jour, plus ce que le taux de change a changé depuis les achats.`,
    partsMissing: (dates) =>
      `L’effet du taux de change ne peut pas être séparé de la variation de l’actif : il n’y a pas de taux pour le ${dates}, ni avant.`,
    fees: "Frais",
    income: "Dividendes et intérêts nets",
    incomeTax: "Impôt retenu sur ces revenus",
    averageUnitCost: "Prix de revient unitaire",
    sellAll: "Tout vendre",
    short: "à découvert",
    owedUnits: (units) => `${units} à racheter`,
    toBuyBack: "Unités à racheter",
    averageSalePrice: "Prix de vente moyen",
    countedValue: "Valeur comptée (gain latent)",
    soldShort: "Vendu à découvert",
    buyBackCost: "Coût du rachat aujourd’hui",
    shortNote: (sold, cost) =>
      `Vendu à découvert : ${sold}, coût du rachat : ${cost}`,
    shortGain: "Gain latent (depuis la vente à découvert)",
    shortPercent: "Rendement depuis la vente à découvert",
    mixedGain: "Gain latent (depuis l’achat ou la vente à découvert)",
    mixedPercent: "Rendement depuis l’achat ou la vente à découvert",
    shortCosts: "Frais d’emprunt et dividendes dus",
    shortParts: (currency) =>
      `Le gain latent est ce que la vente à découvert a rapporté en ${currency}, converti au taux du dernier jour, plus ce que le taux de change a changé depuis les ventes.`,
    shortHint:
      "Ces unités sont empruntées et devront être rachetées : vous gagnez si le cours baisse, vous perdez s’il monte. Un cours peut monter sans limite, donc la perte peut dépasser le montant vendu. Ceci n’est pas un conseil en investissement.",
    buyBackAll: "Tout racheter",
    heldAndShort:
      "Dans Opérations, corrigez ou supprimez une des transactions de cet actif autour de ce jour : son type, sa date, sa quantité ou son compte, par exemple.",
    incomplete: "Données manquantes",
    missingFetch:
      "Mettez à jour, ou associez l’actif à une source, pour compléter les résultats. Vous pouvez aussi saisir ces données :",
    priceOf: (date: string) => `Cours du ${date}`,
    oldPrice: (date: string) => `Cours ancien : ${date}`,
    oldPrices: (assets) => `Cours anciens : ${assets}`,
    oldOpening: (prices) => `Cours ancien au début de la période : ${prices}`,
    oldRates: (rates) => `Taux de change ancien utilisé : ${rates}`,
    oldRate: (rate, day) => `celui du ${rate} pour le ${day}`,
    andOthers: (names, count) => `${names} et ${String(count)} de plus`,
    uncertain: "Résultat incertain : un fractionnement attend votre réponse",
    missing: "Saisissez ces données pour compléter les résultats :",
    missingPrice: (asset, date) =>
      `Cours de ${asset} le ${date}, ou le dernier avant`,
    missingRate: (date) =>
      `Taux de change EUR/USD le ${date}, ou le dernier avant`,
    enter: "Saisir",
  },
  chart: {
    title: "Évolution",
    measure: "Graphique",
    options: "Options du graphique",
    none: "Rien à tracer pour cette période.",
    measures: {
      value: "Valeur",
      worth: "Patrimoine net",
    },
    price: "Cours",
    marketValue: "Valeur de marché",
    investedCapital: "Capital investi",
    sinceStart: (date) =>
      `Chaque jour compte depuis le début de la période, le ${date}.`,
    soldShort: "Vendu à découvert",
    netWorth: "Patrimoine net",
    worthHint:
      "Les espèces d’un compte ne comptent qu’à partir de son premier solde connu.",
    itemHint:
      "Un bien ou une dette ne compte qu’à partir de sa première valeur connue.",
    range: (name, low, high) => `${name} : de ${low} à ${high}.`,
    keys: "Les flèches du clavier parcourent les jours, + et − changent le zoom.",
    zoomIn: "Zoomer",
    zoomOut: "Dézoomer",
    seeAll: "Tout voir",
    table: "Afficher en tableau",
    chart: "Afficher en graphique",
    step: (days) => `Une valeur tous les ${String(days)} jours`,
    dashes: (assets) =>
      `Pointillés : jours où le dernier cours date de plus d’une semaine, pour ${assets}`,
    oldGaps:
      "Pas de valeur les jours sans cours dans la semaine qui précède. Ajoutez des cours à l’actif, ou associez-le à une cotation qui a un historique.",
    noRecent: "pas de cours récent",
    onlyOld:
      "Aucune valeur à afficher : aucun cours n’est assez récent, seul un plus ancien est connu. Ajoutez des cours à l’actif, ou associez-le à une cotation qui a un historique.",
    late: (first, needed) =>
      `Le premier cours connu est du ${first}, après votre première transaction du ${needed}. Une autre cotation a peut-être un historique plus ancien ; sinon, ajoutez des cours à la main.`,
    gaps: "Pas de valeur les jours où un cours ou un taux de change manque",
    nothing:
      "Aucune valeur à afficher : un cours ou un taux de change manque chaque jour.",
    noReturn: "Aucun capital n’a été investi pendant cette période.",
    adjusted:
      "Les achats et les ventes sont en unités d’aujourd’hui, ajustés des fractionnements suivants comme les cours.",
    trades: "Achats et ventes",
    trade: (kind, date, quantity, price) =>
      `${kind}, ${date} : ${quantity} × ${price}`,
    converted: (price, entered) => `${price} (converti ; saisi : ${entered})`,
    tradeWithoutRate: (kind, date, quantity, entered) =>
      `${kind}, ${date} : ${quantity} unités, prix saisi : ${entered}. Absent du graphique, car le taux de change de ce jour manque.`,
    others: (count) => `, et ${String(count)} de plus`,
  },
  market: {
    correct: "Corriger un cours",
    byHand: "Cours saisis à la main",
    noneByHand: "Aucun : tous les cours sont automatiques.",
    noPrice: "Aucun cours pour l’instant.",
    day: "Jour",
    previousDay: "Jour précédent",
    nextDay: "Jour suivant",
    noOwnPrice: "Pas de cours ce jour-là.",
    deletedDay: "Le cours de ce jour a été supprimé à la main.",
    usedInstead: (date) => `Celui du ${date} est utilisé.`,
    noneBefore: "Il n’y en a pas non plus avant.",
    priceFrom: (date) => `cours du ${date}`,
    editThis: "Modifier ce cours",
    addThis: "Ajouter un cours ce jour-là",
    deleteThis: "Supprimer ce cours",
    editOther: (date) => `Modifier le cours du ${date}`,
    tooManyMarks: (count) =>
      `${String(count)} cours saisis à la main ici : zoomez pour voir leurs marques.`,
    deleted: "Supprimé à la main",
    staysDeleted:
      "Aucun cours automatique ne le remplacera, sauf si vous revenez au cours automatique.",
    restore: "Revenir au cours automatique",
    restoreText: (date, price, source) =>
      `${price === null ? "" : `Le cours saisi à la main, ${price}, est supprimé. `}Le cours du ${date} est demandé tout de suite à ${source}. En attendant, ou si la source n’en a pas pour ce jour, le dernier cours précédent est utilisé, s’il existe.`,
    restoring: (date) => `Demande du cours du ${date}…`,
    restored: (date, price) =>
      `Le cours automatique du ${date} est revenu : ${price}.`,
    notRestored: (date, reason) =>
      `Le cours du ${date} n’est pas arrivé. ${reason} La prochaine mise à jour le redemandera. D’ici là, le dernier cours précédent est utilisé, s’il existe.`,
    nothingToRestore: (date) =>
      `La source n’a pas de cours pour le ${date} : le dernier cours précédent est utilisé, s’il existe. Vous pouvez en saisir un à la main.`,
    addPrice: "Nouveau cours",
    editPrice: "Modifier le cours",
    priceHint:
      "Les cours sont ajustés des fractionnements : après un fractionnement, saisissez les anciens cours en unités d’aujourd’hui. Un cours du même jour est remplacé.",
    splits: "Fractionnements",
    noSplit: "Aucun fractionnement.",
    addSplit: "Nouveau fractionnement",
    editSplit: "Modifier le fractionnement",
    splitHint:
      "Premier jour avec le nouveau nombre d’unités. Pour un fractionnement 4 pour 1, 1 unité avant devient 4 après. Ne saisissez un fractionnement qu’une fois effectif.",
    ratio: (after, before) => `${after} pour ${before}`,
    noRate:
      "Aucun taux de change pour l’instant. Il en faut un pour additionner euros et dollars.",
    perDay: "Jour par jour",
    addRate: "Nouveau taux de change",
    editRate: "Modifier le taux de change",
    rateHint: "Un taux du même jour est remplacé.",
    origins: { fetched: "Automatique", manual: "Saisi à la main" },
    delete: "Supprimer cette valeur ?",
  },
  update: {
    title: "Cours et taux de change",
    start: "Mettre à jour les cours",
    running: (done: number, total: number) =>
      total === 0
        ? "Mise à jour des cours…"
        : `Mise à jour des cours : ${String(done)} sur ${String(total)}`,
    nothing:
      "Rien à mettre à jour. Associez un actif à une source pour obtenir ses cours.",
    last: (time: string) => `Dernière mise à jour : ${time}`,
    incomplete: (time: string) => `Dernière mise à jour : ${time}, incomplète`,
    checked: (time: string) => `Cours pour les alertes : ${time}`,
    hourly:
      "Tant que la fenêtre est ouverte, même réduite, l’application leur demande aussi, environ toutes les heures, les cours dont vos alertes actives ont besoin, si la mise à jour ci-dessus est activée ou si les alertes sont vérifiées en arrière-plan.",
    automatic:
      "Mettre à jour à l’ouverture de l’application, au plus toutes les 15 minutes, et proposer le prix d’une nouvelle transaction",
    choices: {
      on: "Oui",
      off: "Non, seulement à la demande",
    },
    privacy: [
      "Yahoo Finance et CoinGecko reçoivent ce que vous tapez dans la recherche d’actifs, les symboles des actifs associés, les dates et heures demandées, dont celles d’une nouvelle transaction, et, comme tout site web, votre adresse IP. Ils ne reçoivent jamais vos quantités, montants, comptes ou notes.",
      "Yahoo Finance donne les cours des actions, des fonds et des cryptomonnaies, les dividendes et les taux de change. Son service n’est pas officiel et peut cesser de fonctionner.",
      "Données fournies par CoinGecko (www.coingecko.com/en/api), seulement pour les cryptomonnaies qui y sont associées. L’historique est limité à un an.",
    ],
  },
  search: {
    label: "Nom, symbole ou ISIN",
    hint: "Ce que vous tapez est envoyé à Yahoo Finance et à CoinGecko.",
    sources: {
      yahoo: "Yahoo Finance",
      coingecko: "CoinGecko (un an d’historique)",
    },
    nothing: "Aucun résultat.",
    unsupported: (currency: string | null) =>
      currency
        ? `Cours en ${currency} : seuls l’euro et le dollar américain sont pris en charge.`
        : "La devise de cette cotation n’est pas connue.",
    otherCurrency: (currency: string) => `Cet actif est en ${currency}.`,
    onlyCurrent: "Seulement son cours actuel : pas d’historique.",
    doubtful:
      "La source ne donne que le cours actuel de cette cotation : ses graphiques n’auraient pas de passé. Une autre cotation du même actif, sur une autre place, a souvent un historique.",
    anyway: "La choisir quand même",
    byHand: "Saisir à la main",
  },
  link: {
    add: "Associer à une source",
    remove: "Dissocier",
    removeText:
      "Les cours ne seront plus mis à jour. Ceux déjà enregistrés sont conservés.",
    linked: (listing: string) => `Cours automatiques : ${listing}`,
    onlyCurrent:
      "La source ne donne que le cours actuel de cette cotation, sans historique : les jours d’avant la première mise à jour n’ont pas de valeur.",
    another: "Choisir une autre cotation",
    keep: "Garder cette cotation",
    none: "Aucune source : les cours sont saisis à la main.",
    replaces:
      "Les cours automatiques d’une autre source sont remplacés. Les transactions et les cours saisis à la main sont conservés.",
  },
  reportedSplit: {
    title: "Fractionnements signalés",
    found: (asset: string, ratio: string, date: string) =>
      `${asset} : fractionnement de ${ratio} le ${date}.`,
    effect: (before: string, after: string) =>
      `Si vous l’appliquez, ${before} unités deviennent ${after}.`,
    owedEffect: (before, after) =>
      `Si vous l’appliquez, ${before} unités à racheter deviennent ${after}.`,
    everywhere:
      "Ces unités et votre réponse concernent tous les comptes, pas seulement celui affiché.",
    apply: "Appliquer",
    ignore: "Ignorer",
    hint: "Ignorez-le si les quantités saisies en tiennent déjà compte. Sans réponse de votre part, les résultats de cet actif sont incertains, comme les totaux qui le comptent.",
  },
  reportedDividend: {
    title: "Dividendes à confirmer",
    found: (asset, account, date) => `${asset}, ${account}, détaché le ${date}`,
    amounts: (gross, quantity, amount) =>
      `${gross} brut : ${quantity} × ${amount}`,
    adjusted: "en unités d’aujourd’hui, après un fractionnement",
    entered: (date) => `Sans doute déjà saisi : un dividende le ${date}.`,
    owed: "À payer au prêteur : ces unités étaient vendues à découvert. Il est compté comme un coût.",
    someOwed:
      "Ceux des unités vendues à découvert sont dus au prêteur : ils sont comptés comme des coûts.",
    confirm: "Confirmer…",
    confirmTitle: "Confirmer le dividende",
    save: "Confirmer",
    ignore: "Ignorer",
    hint: "Signalés par la source du cours, avant impôt. Ils ne comptent dans les résultats qu’une fois confirmés.",
    dateHint:
      "La date de paiement n’est pas connue : celle-ci est le jour du détachement. Corrigez-la, ainsi que les montants, d’après le relevé de votre courtier.",
    usualTax:
      "L’impôt est proposé au taux du dernier dividende de cet actif dans ce compte.",
    all: (count) => `Tout confirmer (${String(count)})`,
    allTitle: "Confirmer tous ces dividendes ?",
    allText: (count) =>
      `${count === 1 ? "Un dividende est ajouté" : `${String(count)} dividendes sont ajoutés`} au montant brut, au jour du détachement, sans impôt retenu (0). Vous pourrez corriger chacun ensuite dans Opérations.`,
    left: (count) =>
      `Laissés de côté, car sans doute déjà saisis : ${String(count)}. Confirmez-les ou ignorez-les un par un.`,
    ignoreAll: (count) => `Tout ignorer (${String(count)})`,
    ignoreAllTitle: "Ignorer tous ces dividendes ?",
    ignoreText:
      "Ils ne seront plus proposés. Vous pourrez toujours saisir un dividende à la main dans Opérations.",
  },
  assets: {
    empty:
      "Aucun actif pour l’instant. Ajoutez les actions, fonds ou cryptomonnaies que vous détenez.",
    all: "Tous les actifs",
    search: "Nom ou symbole",
    found: (count) =>
      count === 1 ? "1 actif trouvé" : `${String(count)} actifs trouvés`,
    watched: "suivi",
    add: "Nouvel actif",
    edit: "Modifier l’actif",
    delete: "Supprimer l’actif ?",
    deleteText: (name) =>
      `« ${name} » sera supprimé avec ses fractionnements, ses cours et ses alertes.`,
    currency: "Changer la devise ?",
    currencyText: (from, to) =>
      `Les cours saisis à la main ne seront pas convertis : 100 ${from} deviendront 100 ${to}. Les cours automatiques, qui sont en ${from}, seront supprimés. Les transactions gardent leurs montants et leur devise : corrigez celles saisies dans la mauvaise.`,
    currencyConfirm: "Changer la devise",
    kinds: {
      stock: "Action",
      etf: "ETF",
      crypto: "Cryptomonnaie",
      other: "Autre",
    },
  },
  watched: {
    title: "Suivis",
    allAccounts: "La même liste pour tous les comptes.",
    watch: "Suivre",
    unwatch: "Ne plus suivre",
    already: "Déjà suivi",
    price: "Dernier cours",
    dayChange: "Variation du jour",
    noChange: (reason) => `Pas de variation du jour : ${reason}.`,
  },
  benchmark: {
    title: "Comparaison avec un indice",
    choice: "Indice",
    none: "Aucun",
    suggestion:
      "Et si le même argent avait été placé dans un indice ? Rien n’est calculé ni demandé tant que vous n’en choisissez pas un. Par exemple, suivez un ETF qui réplique le MSCI World et réinvestit ses dividendes (« capitalisant » ou « Acc ») : dans Actifs, choisissez Ajouter, puis Suivre à côté d’un résultat.",
    choose: "Choisissez un de vos actifs suivis pour voir la comparaison.",
    firstUpdate:
      "La première mise à jour après ce choix demande à sa source ses cours depuis votre première transaction.",
    noPrices: (index) =>
      `Il n’y a pas encore de chiffres : ${index} n’a pas de cours assez ancien pour cette période.`,
    onDemand:
      "Les mises à jour automatiques sont désactivées : rien n’est demandé tant que vous n’utilisez pas ce bouton :",
    empty: "Aucune position à comparer sur cette période.",
    holdings: "Vos positions",
    twin: "Dans l’indice",
    difference: "Écart",
    chart: "Évolution de vos positions et de l’indice",
    points: "L’écart entre les rendements est en points de pourcentage.",
    how: "Chaque achat et chaque vente sont refaits le même jour avec l’indice, pour le même montant hors frais. Vos positions comptent leurs frais, leurs dividendes et l’impôt retenu ; l’indice n’en a aucun.",
    distributing:
      "Un indice qui distribue ses dividendes est désavantagé, car ils ne sont pas comptés : préférez-en un qui les réinvestit.",
    late: (day) =>
      `Le premier cours connu de l’indice est du ${day} : les deux côtés ne comptent qu’à partir du lendemain, pas du début de la période.`,
    earlier:
      "Une mise à jour demande les cours plus anciens de l’indice, s’il y en a.",
    oldTrades: (count, day, price) =>
      `Achats ou ventes avec un cours ancien de l’indice : ${String(count)}. Le premier, du ${day}, utilise le cours du ${price}.`,
    leftOut: (names) =>
      `Non comparés, d’aucun côté : ${names}. Ces chiffres peuvent donc différer de ceux de l’accueil.`,
    parts: {
      short: "ventes à découvert",
      cash: "espèces",
      items: "biens et dettes",
      interest: "intérêts des comptes",
    },
    advice:
      "Ceci ne regarde que le passé, qui ne dit rien de l’avenir. Ceci n’est pas un conseil en investissement.",
  },
  risks: {
    title: "Analyse des risques",
    explained:
      "Des mesures simples de ce que vous possédez aujourd’hui, chacune comparée à une limite. Les limites de départ ne sont que des points de départ, choisis par un agent IA à l’écriture de l’application. Ce n’est pas une norme : changez-les à votre guise. Ces mesures décrivent, sans rien conseiller.",
    settings: "Limites et dépenses",
    limit: (limit, minimum) =>
      minimum ? `Limite : au moins ${limit}` : `Limite : au plus ${limit}`,
    months: (count) => `${count} mois`,
    monthsUnit: "mois",
    sides: {
      below: "Sous la limite",
      at: "Exactement à la limite, qui est respectée",
      above: "Au-dessus de la limite",
    },
    minimumSides: {
      below: "Sous la limite, qui est un minimum",
      at: "Exactement à la limite, qui est respectée",
      above: "Au-dessus de la limite, qui est un minimum",
    },
    unknown: "Non calculable",
    meanings: {
      largest_asset:
        "La part de vos positions qui dépend du cours d’un seul actif. Un ETF large compte ici pour un seul actif, alors qu’il contient des centaines d’entreprises.",
      largest_account:
        "La part de toutes vos positions et espèces connues qui se trouve sur un seul compte, quel que soit le compte choisi. Avec un seul compte, elle est de 100 %.",
      other_currency:
        "La part de vos positions dont le cours est dans une autre devise que celle affichée, et dont la valeur suit le taux de change. La devise est celle du cours, pas de ce qu’un fonds contient.",
      crypto: "La part de vos positions dans des actifs de type cryptomonnaie.",
      fees: "Les frais de vos transactions des 12 derniers mois, comparés au capital investi en moyenne sur ces mois, comme pour le rendement. Les frais courants d’un fonds et les frais d’emprunt ne sont pas comptés.",
      reserve:
        "Le temps pendant lequel les espèces de vos comptes paieraient vos dépenses. Seuls les comptes dont un solde est connu comptent. L’épargne saisie dans « Biens et dettes » ne compte pas.",
      short_sales:
        "Ce que coûterait aujourd’hui le rachat des unités vendues à découvert, comparé à la valeur de ce que vous détenez. Ce coût monte avec leur cours.",
    },
    gaps: {
      nothing_held: "rien qui ait une valeur n’est détenu.",
      nothing_owned: "aucune unité qui ait une valeur ni espèces connues.",
      nothing_invested: "rien n’a été détenu pendant les 12 derniers mois.",
      all_excluded: "vous avez écarté tous les actifs que vous détenez.",
      only_shorts:
        "il n’y a que des ventes à découvert, et rien de détenu à quoi les comparer.",
      no_balance: "aucun solde d’espèces n’est connu.",
      no_expenses: "aucune dépense mensuelle n’est saisie.",
      incomplete: "une valeur n’est pas connue.",
      failed: "une valeur n’est pas connue.",
    },
    reason: (reason) => `Raison : ${reason}`,
    assets: (names) => `Actifs concernés : ${names}`,
    accounts: (names) => `Comptes concernés : ${names}`,
    enterExpenses: "Saisir les dépenses mensuelles",
    excluded: (count) => `Actifs écartés (${String(count)})`,
    exclude: "Écarter un actif de cette mesure",
    leaveOut: "Écarter",
    chooseAsset: "Choisir un actif",
    excludeHint:
      "Il ne peut plus être le plus gros, mais compte toujours dans le total des positions.",
    include: (name) => `Compter à nouveau ${name}`,
    off: (names) => `Désactivées : ${names}`,
    allOff: "Toutes les mesures sont désactivées.",
    oldOpening: (prices) =>
      `Cours anciens il y a 12 mois, utilisés pour les frais : ${prices}`,
    check: (name) => `Afficher « ${name} »`,
    limitOf: (name, unit) => `Limite (${unit}) : ${name}`,
    expensesHint:
      "Dans la devise affichée seulement. Le simulateur FIRE utilise aussi ces dépenses, multipliées par douze, tant que les siennes sont vides.",
    ranges:
      "Une limite va de 0 à 100 %, jusqu’à 1 000 % pour les ventes à découvert et jusqu’à 120 mois pour la réserve.",
    restore: "Rétablir les valeurs de départ",
    restored:
      "Les limites de départ sont rétablies, et toutes les mesures et tous les actifs comptent à nouveau. Les dépenses restent. Enregistrez pour appliquer.",
  },
  transactions: {
    title: "Transactions",
    empty: "Aucune transaction pour l’instant.",
    needs: "Ajoutez d’abord un compte et un actif.",
    needsAccount: "Pour ajouter une transaction, ajoutez d’abord un compte.",
    create: "Ajouter une transaction",
    added: "La transaction est ajoutée.",
    add: "Nouvelle transaction",
    edit: "Modifier la transaction",
    delete: "Supprimer la transaction ?",
    deleteText: (kind, quantity, asset, date) =>
      `${kind}, ${quantity} × ${asset}, ${date}`,
    kinds: {
      buy: "Achat",
      sell: "Vente",
      short_sell: "Vente à découvert",
      buy_back: "Rachat à découvert",
    },
    shortHint:
      "Vous vendez des unités empruntées à votre courtier, à racheter plus tard. Vous gagnez si le cours baisse. S’il monte, la perte peut dépasser le montant vendu. Ceci n’est pas un conseil en investissement.",
    noTotal: "Total trop grand",
    buyBackHint:
      "Vous rachetez des unités vendues à découvert pour les rendre au prêteur.",
    hint: "Saisissez le prix et la quantité tels qu’ils étaient ce jour-là, même si un fractionnement a suivi.",
  },
  blocked: {
    title: "Ventes à modifier aussi",
    text: "Avec ce changement, ces ventes dépasseraient la quantité détenue sur le compte. Chacune se voit proposer ce qu’il lui reste à vendre ce jour-là. Vous pouvez changer ces quantités ; 0 supprime la vente.",
    correctText:
      "Ces ventes dépassent la quantité détenue sur le compte. Chacune se voit proposer ce qu’il lui reste à vendre ce jour-là. Vous pouvez changer ces quantités ; 0 supprime la vente.",
    hint: "Tout est enregistré ensemble, ou rien. Les dates, prix et frais ne changent pas : pensez à ajuster les frais si besoin.",
    sale: (quantity, price) => `Vente de ${quantity} à ${price}`,
    quantity: "Nouvelle quantité",
    deleted: "Cette vente sera supprimée.",
    tooMuch: (held) => `Trop : il reste ${held} à vendre à ce moment-là.`,
    renewed:
      "Le portefeuille a changé entre-temps : rien n’a été enregistré. Voici la nouvelle proposition.",
    unblocked:
      "Le portefeuille a changé entre-temps : rien n’a été enregistré. Plus rien ne bloque le changement : vous pouvez enregistrer.",
    save: "Tout enregistrer",
    held: (quantity) => `Détenu à ce moment-là : ${quantity}.`,
    fill: "Utiliser cette quantité",
    correct: "Corriger les ventes",
  },
  blockedBuyBacks: {
    title: "Rachats à modifier aussi",
    text: "Avec ce changement, ces rachats dépasseraient la quantité vendue à découvert sur le compte. Chacun se voit proposer ce qu’il reste à racheter ce jour-là. Vous pouvez changer ces quantités ; 0 supprime le rachat.",
    correctText:
      "Ces rachats dépassent la quantité vendue à découvert sur le compte. Chacun se voit proposer ce qu’il reste à racheter ce jour-là. Vous pouvez changer ces quantités ; 0 supprime le rachat.",
    sale: (quantity, price) => `Rachat de ${quantity} à ${price}`,
    deleted: "Ce rachat sera supprimé.",
    tooMuch: (held) => `Trop : il reste ${held} à racheter à ce moment-là.`,
    held: (quantity) => `À racheter à ce moment-là : ${quantity}.`,
    correct: "Corriger les rachats",
  },
  calendar: {
    show: "Afficher les transactions en",
    views: { calendar: "Calendrier", list: "Liste" },
    previous: "Mois précédent",
    next: "Mois suivant",
    previousBusy: "Mois précédent avec opérations",
    nextBusy: "Mois suivant avec opérations",
    month: "Mois",
    year: "Année",
    operations: {
      buy: "Achat",
      sell: "Vente",
      short_sell: "Vente à découvert",
      buy_back: "Rachat à découvert",
      dividend: "Dividende",
      interest: "Intérêts",
      borrow_fee: "Frais d’emprunt",
      owed_dividend: "Dividende dû",
    },
    counts: {
      buy: (count) => (count === 1 ? "1 achat" : `${String(count)} achats`),
      sell: (count) => (count === 1 ? "1 vente" : `${String(count)} ventes`),
      short_sell: (count) =>
        count === 1
          ? "1 vente à découvert"
          : `${String(count)} ventes à découvert`,
      buy_back: (count) =>
        count === 1
          ? "1 rachat à découvert"
          : `${String(count)} rachats à découvert`,
      borrow_fee: (count) =>
        count === 1
          ? "1 paiement de frais d’emprunt"
          : `${String(count)} paiements de frais d’emprunt`,
      owed_dividend: (count) =>
        count === 1 ? "1 dividende dû" : `${String(count)} dividendes dus`,
      dividend: (count) =>
        count === 1 ? "1 dividende" : `${String(count)} dividendes`,
      interest: (count) =>
        count === 1
          ? "1 versement d’intérêts"
          : `${String(count)} versements d’intérêts`,
    },
    none: "Aucune opération ce jour-là.",
    hidden: "Les filtres masquent les opérations de ce jour.",
    add: "Ajouter ce jour-là",
    addIncome: "Ajouter un revenu ce jour-là",
    addAnyIncome: "Ajouter un revenu ou un coût ce jour-là",
  },
  income: {
    show: "Afficher",
    filters: {
      all: "Tout",
      trades: "Achats et ventes",
      incomes: "Dividendes et intérêts",
    },
    title: "Dividendes et intérêts",
    addTitle: "Nouveau dividende ou intérêt",
    addAnyTitle: "Nouveau revenu ou coût d’une vente à découvert",
    edit: "Modifier le dividende ou l’intérêt",
    editCost: "Modifier le coût d’une vente à découvert",
    delete: "Supprimer cette entrée ?",
    deleteText: (name, asset, date) =>
      asset ? `${name}, ${asset}, ${date}` : `${name}, ${date}`,
    staysDeleted:
      "Si la source avait proposé ce dividende, il ne sera plus proposé.",
    kinds: {
      dividend: "Dividende",
      interest: "Intérêts",
      borrow_fee: "Frais d’emprunt",
      owed_dividend: "Dividende dû au prêteur",
    },
    paid: (amount) => `${amount} payés`,
    withheld: (tax) =>
      tax === null ? "brut, sans impôt" : `brut, dont ${tax} d’impôt`,
    costHints: {
      borrow_fee:
        "Ce que votre courtier demande pour vous prêter des unités vendues à découvert, au jour où il le prélève.",
      owed_dividend:
        "Le dividende versé pendant une vente à découvert revient au prêteur : votre courtier vous le prélève. La date est celle du paiement.",
    },
    noAsset: "Aucun",
    amounts: (gross, tax) =>
      `${gross} brut, ${tax === null ? "aucun impôt" : `${tax} d’impôt`} retenu`,
    hint: "La date du paiement. L’impôt est la part du montant brut que vous n’avez pas reçue : 0 s’il n’y en a pas.",
  },
  cash: {
    title: "Espèces",
    explained:
      "Facultatif. Un compte est suivi à partir d’un solde connu : ce qu’il contient à la fin d’un jour. Ensuite, ses ventes, revenus, achats et frais modifient ce solde tout seuls.",
    today: "Espèces aujourd’hui",
    allAccounts: "Tous",
    add: "Ajouter des espèces",
    addTitle: "Nouvelle entrée d’espèces",
    edit: "Modifier l’entrée d’espèces",
    delete: "Supprimer cette entrée ?",
    kinds: {
      balance: "Solde connu",
      deposit: "Dépôt",
      withdrawal: "Retrait",
    },
    transfer: "Virement ou change",
    balance: "Solde",
    from: "Du compte",
    to: "Vers le compte",
    entry: (kind, amount, account, date) =>
      `${kind}, ${amount}, ${account}, ${date}`,
    balanceHint:
      "Le solde à la fin de ce jour, avec tous les mouvements de ce jour. Il peut être négatif.",
    shortBalanceHint:
      "Ce compte a une vente à découvert en cours ce jour-là : saisissez le solde sans l’argent reçu des ventes à découvert. Cet argent s’ajoute au moment du rachat.",
    moveHint:
      "Compte seulement après un solde connu du compte : celui-ci inclut déjà tous les mouvements jusqu’à la fin de son jour.",
    notFollowed:
      "Pour l’instant, un compte choisi n’a aucun solde connu : ses espèces ne sont pas suivies.",
    gap: (computed, difference, estimated) =>
      `Solde calculé ce jour-là : ${computed}${estimated ? ", estimation" : ""}. Différence : ${difference}. Le solde saisi remplace le solde calculé.`,
    of: (amounts) => `Espèces : ${amounts}`,
    since: (date) => `Solde connu du ${date}`,
    negative:
      "Solde calculé négatif : il manque peut-être un dépôt. Un nouveau solde connu le corrige.",
    estimated:
      "Espèces estimées : des montants dans l’autre devise sont convertis au taux de leur jour. Un nouveau solde connu les corrige.",
    estimate: (amount) => `${amount} (estimation)`,
    missingRate: (currency) =>
      `${currency} : un taux de change manque, voir l’accueil`,
    tooLarge: (currency) =>
      `${currency} : un montant est trop grand pour le calcul`,
    disputed: (currency, date) =>
      `${currency} : deux soldes différents sont connus le ${date}. Corrigez ou supprimez l’un des deux.`,
  },
  worth: {
    title: "Patrimoine net",
    total: "Total",
    holdings: "Positions",
    cash: "Espèces",
    property: "Biens",
    debts: "Dettes",
    shortExchange: "Effet du change sur les ventes à découvert",
    shortHint:
      "Votre courtier garde l’argent de vos ventes à découvert jusqu’au rachat. Le taux de change a varié depuis ces ventes : cette ligne montre ce que cet argent y a gagné ou perdu.",
    hint: (day) =>
      `Au ${day}. Le gain net et le rendement ne concernent que les positions.`,
    of: (total) => `Patrimoine net : ${total}`,
    withoutItems:
      "Les biens et les dettes n’appartiennent à aucun compte : ils ne comptent qu’avec tous les comptes.",
  },
  background: {
    choice: "Vérifier les alertes en arrière-plan",
    choices: {
      on: "Oui, environ toutes les heures",
      off: "Non, seulement quand l’application est ouverte",
    },
    states: {
      none: "Les alertes ne sont vérifiées que lorsque l’application est ouverte.",
      off: "Les alertes ne sont vérifiées que lorsque l’application est ouverte.",
      impossible:
        "Les alertes ne sont vérifiées que lorsque l’application est ouverte : les vérifier quand elle est fermée demande une session gérée par systemd, que ce système n’a pas.",
      forbidden:
        "Android n’autorise pas les notifications de l’application : les alertes ne sont vérifiées que lorsqu’elle est ouverte. Vous pouvez changer d’avis ici ou dans les réglages d’Android.",
      idle: "Sans alerte active, rien n’est vérifié en arrière-plan.",
      on: "Les alertes sont aussi vérifiées environ toutes les heures quand l’application est fermée, et une notification vous prévient.",
    },
    allow: "Autoriser les notifications",
    offer: "Vérifier aussi en arrière-plan…",
    question:
      "Vérifier aussi les alertes quand l’application est fermée\u00a0?",
    explained:
      "Environ toutes les heures, l’application vérifie vos alertes et vous prévient par une notification si l’une est atteinte.",
    privacy:
      "Une vérification en arrière-plan contacte Yahoo Finance et CoinGecko, donc environ toutes les heures. Ils reçoivent les symboles des actifs que vos alertes surveillent, ou de tous vos actifs détenus si une alerte porte sur la valeur du portefeuille, les dates demandées et votre adresse IP, jamais vos quantités, montants, comptes ou notes.",
    permission: "Il faut ensuite autoriser les notifications dans Android.",
    later:
      "Sinon, vos alertes restent vérifiées quand l’application est ouverte. Vous pouvez changer d’avis dans les réglages de l’application.",
    delays:
      "Android choisit le moment et peut retarder une vérification, surtout avec l’économiseur de batterie, ou les empêcher toutes si l’utilisation de la batterie par l’application est restreinte dans ses réglages.",
    session:
      "Un minuteur de votre session (systemd) lance chaque vérification, seulement quand votre session est ouverte, que l’ordinateur n’est pas en veille et que la fenêtre est fermée. Tant que la fenêtre est ouverte, même réduite, l’application vérifie elle-même environ toutes les heures, et ne vous notifie que si vous utilisez une autre fenêtre : sinon, l’accueil vous prévient. La notification vient de votre bureau, qui peut l’afficher sur un écran verrouillé. Désactiver les vérifications supprime ce minuteur.",
    accept: "Vérifier en arrière-plan",
    decline: "Pas maintenant",
  },
  alerts: {
    explained:
      "Une alerte vous prévient quand sa condition devient vraie, puis chaque fois qu’elle le redevient, au plus une fois par jour. Les cours peuvent avoir du retard, et une alerte n’est pas un conseil en investissement.",
    empty: "Aucune alerte pour l’instant.",
    add: "Nouvelle alerte",
    create: "Créer une alerte",
    added: "L’alerte est ajoutée. La rubrique Alertes les montre toutes.",
    edit: "Modifier l’alerte",
    delete: "Supprimer cette alerte ?",
    now: "Actuellement",
    state: "État",
    kinds: {
      price: "Cours d’un actif",
      day_change: "Variation du jour",
      gain: "Gain depuis l’achat",
      value: "Valeur du portefeuille",
    },
    sides: {
      price: { above: "Au moins", below: "Au plus" },
      day_change: { above: "Hausse d’au moins", below: "Baisse d’au moins" },
      gain: { above: "Gain d’au moins", below: "Perte d’au moins" },
      value: { above: "Au moins", below: "Au plus" },
    },
    rules: {
      price: {
        above: (price) => `cours de ${price} ou plus`,
        below: (price) => `cours de ${price} ou moins`,
      },
      day_change: {
        above: (percent) => `hausse du jour de ${percent} ou plus`,
        below: (percent) => `baisse du jour de ${percent} ou plus`,
      },
      gain: {
        above: (percent) => `gain depuis l’achat de ${percent} ou plus`,
        below: (percent) => `perte depuis l’achat de ${percent} ou plus`,
      },
      value: {
        above: (value) => `Portefeuille d’une valeur de ${value} ou plus`,
        below: (value) => `Portefeuille d’une valeur de ${value} ou moins`,
      },
    },
    hints: {
      price:
        "Dans la devise de l’actif. Les fractionnements suivants ajustent ce cours tout seuls.",
      day_change:
        "Le dernier cours comparé à celui du jour précédent qui en a un.",
      gain: "Le dernier cours comparé au prix de revient moyen des unités détenues, tous comptes réunis et sans les frais.",
      value:
        "La valeur de marché de toutes les positions, sans les espèces, les biens ni les dettes.",
    },
    shortHint:
      "Pour une vente à découvert, le cours est comparé au prix de vente moyen : elle gagne quand il baisse, et peut perdre plus de 100 %.",
    already:
      "La condition est déjà vraie : cette alerte ne vous préviendra qu’après avoir été fausse une fois.",
    adjusted: (price) => `Ajusté des fractionnements, saisi : ${price}`,
    paused: "En pause",
    active: "Active",
    pause: "Mettre en pause",
    resume: "Reprendre",
    armed: "Pas atteinte : vous serez prévenu",
    reached: (date) => `Atteinte depuis le ${date}`,
    reachedNow: "Atteinte",
    notChecked: (reason) => `Vérification impossible : ${reason}`,
    unchecked: {
      nothing_held: () => "rien n’est détenu",
      no_cost: () => "les unités détenues n’ont rien coûté",
      no_price: (asset) => `${asset} n’a pas de cours`,
      no_earlier_price: () =>
        "il n’y a pas de cours dans la semaine avant le dernier",
      old_price: (asset, date) =>
        `le dernier cours de ${asset}, du ${date}, a plus d’une semaine`,
      no_rate: () => "un taux de change manque",
      pending_split: (asset) =>
        `un fractionnement de ${asset} attend votre réponse dans l’accueil`,
      split: (asset, date) =>
        `il faut un cours d’après le fractionnement de ${asset} du ${date}`,
      other_currency: () =>
        "la devise de l’actif a changé, saisissez à nouveau le cours",
      oversold: (asset) =>
        `les transactions de ${asset} sont à corriger : elles vendent ou rachètent plus que possible`,
      overflow: () => "les nombres sont trop grands",
    },
    fired: "Alertes atteintes",
    told: (date, value) => `Atteinte le ${date} : ${value}.`,
    dismiss: "Vu",
    others: (count) => `Et ${String(count)} de plus.`,
  },
  property: {
    explained:
      "Facultatif. Ce que vous possédez sans cours de marché et ce que vous devez comptent dans le patrimoine net de l’accueil, mais ni dans le gain net, ni dans le rendement.",
    empty:
      "Rien pour l’instant. Ajoutez par exemple un logement, un livret ou un crédit.",
    add: "Nouveau bien ou nouvelle dette",
    edit: "Modifier le bien ou la dette",
    owned: "Biens",
    owed: "Dettes",
    kinds: {
      real_estate: "Immobilier",
      savings: "Épargne",
      vehicle: "Véhicule",
      other_asset: "Autre bien",
      mortgage: "Crédit immobilier",
      loan: "Autre crédit",
      other_debt: "Autre dette",
    },
    valueHint:
      "La valeur à la fin de ce jour. Elle compte à partir de là, jusqu’à la prochaine que vous saisirez.",
    owedHint:
      "Ce qu’il reste à rembourser à la fin de ce jour, en positif. Ce montant compte à partir de là, jusqu’au prochain que vous saisirez.",
    savingsHint:
      "Si vous suivez déjà cette épargne dans les espèces d’un compte, ne l’ajoutez pas ici : elle compterait deux fois.",
    currencyHint: (from, to) =>
      `Les valeurs ne sont pas converties : 100 ${from} deviendront 100 ${to}.`,
    today: "Aujourd’hui",
    of: (date) => `Valeur du ${date}`,
    old: (date) => `Valeur de plus d’un an : ${date}`,
    oldValues: (names) => `Valeurs de plus d’un an : ${names}`,
    sold: (date) => `Vendu ou clos depuis le ${date}`,
    repaid: (date) => `Remboursé depuis le ${date}`,
    noValue: "Pas encore de valeur",
    update: "Mettre à jour",
    last: (value, date) => `Dernière valeur : ${value}, ${date}.`,
    replaces: "Une valeur du même jour est remplacée.",
    values: "Valeurs connues",
    addValue: "Nouvelle valeur",
    editValue: "Modifier la valeur",
    none: "Aucune valeur : cet élément ne compte pas.",
    chart: "Évolution",
    beforeFirst: "Pas de valeur avant la première connue",
    nothing: "Aucune valeur n’était encore connue pendant cette période.",
    end: "Vendu ou clos…",
    endTitle: "Vendu ou clos",
    endDebt: "Remboursé…",
    endDebtTitle: "Remboursé",
    endText:
      "À partir de ce jour, cet élément ne compte plus. Ses valeurs passées restent dans les graphiques.",
    delete: "Supprimer avec toutes ses valeurs ?",
    deleteText: (name) =>
      `« ${name} » et toutes ses valeurs seront supprimés, y compris des graphiques passés. Si vous l’avez vendu ou remboursé, indiquez-le plutôt.`,
  },
  fire: {
    title: "Indépendance financière (FIRE)",
    explained:
      "Estime quand votre patrimoine pourrait payer vos dépenses. Tout est en monnaie d’aujourd’hui : l’inflation est retirée du rendement.",
    allAccounts: (name) =>
      `Ce simulateur porte sur tout votre patrimoine, pas seulement sur « ${name} » : les biens et les dettes n’appartiennent à aucun compte.`,
    typed:
      "Le patrimoine de départ est celui que vous avez saisi. Laissez-le vide pour partir de votre patrimoine net.",
    startFrom: (amount) =>
      `Patrimoine de départ : ${amount}, d’après votre patrimoine net d’aujourd’hui.`,
    debts: (amount) => `Vos dettes y comptent, ${amount}.`,
    debtsAlone: "Même celles d’un bien qui n’y compte pas.",
    goods: (amount) => `Compter les biens, ${amount}`,
    goodsHint:
      "Ce que vous avez saisi dans « Biens et dettes », épargne comprise.",
    goodsCounted:
      "Tout est alors supposé rapporter le rendement saisi. Le logement où vous vivez ne rapporte rien à retirer : le résultat peut être trop optimiste.",
    incomplete:
      "Le patrimoine net est incomplet et ne peut pas servir de départ. Vous pouvez en saisir un à la place.",
    limits:
      "Le taux de retrait va jusqu’à 100 %, le rendement et l’inflation de −50 % à 100 %.",
    result: "Estimation",
    needsExpenses:
      "Saisissez les dépenses que vous auriez par an pour connaître l’objectif.",
    fromMonthly: (amount) =>
      `Dépenses par an : ${amount}, soit douze fois les dépenses mensuelles saisies dans « Analyse des risques ».`,
    needsSaving:
      "Saisissez votre épargne par mois, ou zéro, pour savoir quand il pourrait être atteint.",
    target: "Objectif",
    time: "Temps restant, environ",
    date: "Vers",
    monthly: "Retrait possible par mois aujourd’hui",
    already: "Déjà atteint",
    never: "Jamais dans ces conditions",
    duration: (years, months) =>
      [
        years > 0 && `${String(years)} ${years === 1 ? "an" : "ans"}`,
        months > 0 && `${String(months)} mois`,
      ]
        .filter((part) => part !== false)
        .join(" et "),
    withReturn: (percent) => `Rendement de ${percent}`,
    otherwise: (percent, time) =>
      `Avec un rendement de ${percent} : ${time.toLowerCase()}.`,
    warnings: [
      "Un rendement constant n’existe pas : les marchés montent et descendent, et une baisse au mauvais moment change tout.",
      "Les impôts et les prélèvements sociaux ne sont pas comptés.",
      "La règle des 4 % vient de données passées des États-Unis, sur 30 ans. Elle ne promet rien.",
      "C’est une estimation, pas un conseil.",
    ],
    chart: "Évolution du patrimoine",
    curves:
      "En monnaie d’aujourd’hui. Une courbe s’arrête quand elle atteint l’objectif, ou quand il ne reste rien. Celle qui prend plus de deux fois le temps estimé est coupée.",
  },
  proposal: {
    ask: "Proposer un prix",
    asking: "Recherche du prix…",
    unlinked:
      "Pour que ce prix soit proposé, associez l’actif à une source : ouvrez-le dans Actifs, puis Réglages de l’actif.",
    proposed: (source) => `Prix proposé, à titre d’estimation : ${source}.`,
    latest: (moment) => `dernier cours, du ${moment}`,
    minute: (moment) => `dernier cours au ${moment}, à la minute près`,
    five_minutes: (moment) => `dernier cours au ${moment}, à cinq minutes près`,
    hour: (moment) => `dernier cours au ${moment}, à une heure près`,
    day: (date) => `cours de clôture du ${date}`,
    converted: (price, rate, date) =>
      `Converti depuis ${price} au taux du ${date} : ${rate} dollar pour un euro.`,
    beforeSplit:
      "Il est en unités de ce jour-là, avant un fractionnement ultérieur.",
    prefer: "Préférez le prix du relevé de votre courtier.",
    failed: (reason) => `Pas de prix proposé. ${reason}`,
    noPrice: "La source n’a pas de cours pour ce moment.",
  },
  privacy: {
    hide: "Masquer les montants",
    hint: "Sur cet appareil, les montants et les quantités deviennent des points ; les pourcentages et les cours restent. Les formulaires, les confirmations, les exports et les notifications montrent toujours vos montants.",
  },
  settings: {
    language: "Langue",
    currency: "Devise affichée",
    theme: "Thème",
    system: "Système",
    light: "Clair",
    dark: "Sombre",
  },
  exchange: {
    title: "Autres applications",
    explained:
      "Un fichier pour un tableur ou une autre application, avec vos transactions, fractionnements, dividendes, intérêts, espèces, biens et dettes. Il ne contient ni cours ni taux de change : il ne remplace pas une sauvegarde.",
    export: "Exporter les données",
    format: "Format",
    formats: {
      csv: "CSV, point décimal",
      csv_fr: "CSV, virgule décimale (tableur français)",
      json: "JSON",
    },
    exportHint:
      "Toute personne qui a le fichier peut le lire. Le format est décrit dans le README du projet.",
    exported: "Le fichier est enregistré.",
    import: "Importer des données",
    importHint:
      "Un tableau CSV d’un courtier ou d’une banque, ou un fichier exporté ici. Vous voyez ce qu’il contient avant tout ajout.",
    imported: (rows) =>
      rows === 0
        ? "Les comptes et les actifs ont été ajoutés."
        : rows === 1
          ? "1 ligne a été ajoutée."
          : `${String(rows)} lignes ont été ajoutées.`,
    linkHint:
      "Pour suivre les cours des nouveaux actifs, choisissez leur source dans Actifs.",
    columns: "Que contient chaque colonne ?",
    columnsHint:
      "Sans le prix d’une unité, choisissez le total dans « Montant » : le prix est alors le total divisé par la quantité. Pour un dividende, c’est le montant avant impôt.",
    moreColumns: "Autres colonnes",
    noColumn: "Aucune",
    column: (number) => `Colonne ${String(number)}`,
    examples: (name, examples) => `${name} (${examples})`,
    table: (rows) =>
      rows === 1
        ? "Le tableau a 1 ligne."
        : `Le tableau a ${String(rows)} lignes.`,
    separator: "Séparateur",
    separators: {
      ";": "Point-virgule",
      ",": "Virgule",
      "\t": "Tabulation",
      "|": "Barre",
    },
    header: "Noms des colonnes",
    headers: { yes: "Dans le fichier", no: "Aucun" },
    next: "Continuer",
    fields: {
      date: "Date",
      time: "Heure",
      type: "Type",
      account: "Compte",
      asset: "Nom de l’actif",
      symbol: "Symbole",
      isin: "ISIN",
      quantity: "Quantité",
      price: "Prix d’une unité",
      amount: "Montant",
      currency: "Devise",
      fee: "Frais",
      fee_currency: "Devise des frais",
      tax: "Impôt retenu",
      note: "Note",
      split_from: "Unités avant un fractionnement",
      split_to: "Unités après un fractionnement",
      account_currency: "Devise du compte",
      asset_kind: "Type de l’actif",
      asset_currency: "Devise de l’actif",
      id: "Identifiant",
      account_id: "Identifiant du compte",
      asset_id: "Identifiant de l’actif",
      tags: "Étiquettes de l’opération",
      asset_tags: "Étiquettes de l’actif",
    },
    choose: "À choisir",
    dates: "Dates comme 03/04/2024",
    dateOrders: {
      day_first: "Jour d’abord (3 avril)",
      month_first: "Mois d’abord (4 mars)",
    },
    numbers: "Nombres comme 1,234",
    decimalSigns: {
      comma: "Virgule décimale : un peu plus de un",
      point: "Point décimal : plus de mille",
    },
    defaultKind: "Lignes sans type",
    intoAccount: "Compte des lignes qui n’en ont pas",
    newAccount: "Nouveau compte",
    accountName: "Nom du nouveau compte",
    defaultCurrency: "Montants sans devise",
    totalWithFee: "Le montant d’un achat ou d’une vente",
    totals: { without: "Ne compte pas les frais", with: "Compte les frais" },
    assetKind: "Type des nouveaux actifs",
    kinds: "Types dans le fichier",
    accounts: "Comptes dans le fichier",
    assets: "Actifs dans le fichier",
    found: (name, rows) =>
      rows === 1 ? `${name} (1 ligne)` : `${name} (${String(rows)} lignes)`,
    kindOf: (name) => `Type de ${name}`,
    targets: { new: "Créer", leave_out: "Laisser de côté" },
    meanings: {
      buy: "Achat",
      sell: "Vente",
      trade: "Achat, ou vente si la quantité est négative",
      short_sell: "Vente à découvert",
      buy_back: "Rachat à découvert",
      borrow_fee: "Frais d’emprunt",
      owed_dividend: "Dividende dû au prêteur",
      dividend: "Dividende",
      interest: "Intérêts",
      deposit: "Dépôt",
      withdrawal: "Retrait",
      transfer: "Dépôt, ou retrait si le montant est négatif",
      balance: "Solde connu",
      value: "Valeur d’un bien ou d’une dette",
      split: "Fractionnement",
      leave_out: "Laisser de côté",
    },
    rows: "Lignes",
    show: "Afficher",
    all: (rows) => `Toutes (${String(rows)})`,
    statuses: {
      add: "À ajouter",
      doubtful: "À vérifier",
      refused: "Refusées",
      duplicate: "Sans doute déjà là",
      present: "Déjà là",
      different: "Déjà là, différentes",
      left_out: "Laissées de côté",
    },
    status: (name, rows) => `${name} (${String(rows)})`,
    explanations: {
      duplicate: "La même opération est déjà dans le portefeuille.",
      different: "Le portefeuille garde sa version.",
    },
    addDoubtful: "Ajouter aussi les lignes à vérifier",
    line: "Ligne",
    addLine: (number) => `Ajouter la ligne ${String(number)}`,
    content: "Contenu",
    result: "Résultat",
    causes: {
      missing: (field) => `${field} : il n’y a rien.`,
      invalid: (field) => `${field} : ce texte n’est pas utilisable.`,
      ambiguous: (field) => `${field} : il y a deux lectures possibles.`,
      sign: (field) => `${field} : le signe ne va pas avec le type.`,
      above_hundred: "Une baisse ou une perte ne peut pas dépasser 100 %.",
      tax_above_gross: () => "L’impôt dépasse le montant.",
      too_large: () => "Les nombres sont trop grands.",
      too_many_cells: () =>
        "Cette ligne a plus de cellules que le tableau n’a de colonnes.",
      repeated_id: () => "Une ligne précédente a le même identifiant.",
      day_taken: () => "Il y en a déjà un autre ce jour-là.",
      oversell: () =>
        "Plus d’unités seraient vendues que le compte n’en détient, ce jour-là ou après.",
      over_buy_back: () =>
        "Plus d’unités seraient rachetées que le compte n’en a vendu à découvert, ce jour-là ou après.",
      held_and_short: () =>
        "Le compte aurait à la fois des unités détenues et des unités vendues à découvert de cet actif.",
      mismatch: () =>
        "Le montant n’est pas la quantité multipliée par le prix. Vérifiez les colonnes, la devise et les nombres.",
      unused: (field) =>
        `${field} : ce type d’opération ne peut pas l’enregistrer.`,
      future: () => "La date est dans le futur.",
      similar: () =>
        "Le portefeuille a déjà une opération très proche, à une autre date ou un autre prix.",
    },
    creates: (accounts, assets) =>
      `Nouveaux comptes : ${String(accounts)}. Nouveaux actifs : ${String(assets)}.`,
    run: (rows) =>
      rows === 1 ? "Ajouter 1 ligne" : `Ajouter ${String(rows)} lignes`,
    runNew: "Ajouter les comptes et les actifs",
    nothing: "Il n’y a rien à ajouter.",
    deletedReturns:
      "Ce que vous avez supprimé depuis l’export revient, sauf si vous décochez sa ligne.",
    allOrNothing: "En cas d’échec, rien n’est ajouté.",
  },
  backup: {
    title: "Sauvegarde",
    export: "Exporter une sauvegarde",
    import: "Importer une sauvegarde",
    exportHint:
      "Un fichier de sauvegarde contient tout votre portefeuille, y compris les éléments supprimés.",
    importHint:
      "Importer une sauvegarde remplace tout le portefeuille. Vous voyez d’abord ce qu’elle contient.",
    exported: "La sauvegarde est enregistrée.",
    notChosen: "Aucun fichier n’a été choisi. Rien n’a été modifié.",
    automatic: "Sauvegardes automatiques",
    automaticHint:
      "Créées sur cet appareil avant chaque import, fusion ou restauration, et avant qu’une mise à jour change le format des données. 10 sont gardées : les plus récentes, avec toujours les 2 dernières de chaque raison. Elles disparaissent avec les données de l’application : exportez aussi une sauvegarde et gardez-la ailleurs.",
    reason: "Raison",
    restore: "Restaurer",
    confirm: "Remplacer le portefeuille ?",
    current: "Portefeuille actuel",
    replacement: "Sauvegarde",
    lastChange: "Dernière modification",
    unreadable: "Il ne peut pas être lu.",
    confirmText:
      "La sauvegarde remplace tout. Le portefeuille actuel est d’abord ajouté aux sauvegardes automatiques.",
    confirmUnreadable:
      "La sauvegarde remplace tout. Le fichier illisible est d’abord copié dans le dossier des sauvegardes de l’application.",
    replace: "Remplacer",
    demo: "Les sauvegardes ne sont pas disponibles dans la démo : ses données sont fictives et ne sont pas enregistrées.",
    chooseFile: "Choisir le fichier",
    withoutPassword:
      "Sans mot de passe, toute personne qui a le fichier peut le lire.",
    withPassword:
      "Le fichier est chiffré. Si vous perdez le mot de passe, personne ne pourra récupérer le contenu.",
    unlock: "Sauvegarde avec mot de passe",
    unlockHint:
      "Saisissez le mot de passe choisi pour cette sauvegarde. S’il est perdu, elle ne peut plus être ouverte.",
    open: "Ouvrir",
    copy: (name) => `Copier les données de ${name}`,
    reasons: {
      "before-restore": "Avant une restauration",
      "before-update": "Avant une mise à jour",
      "before-merge": "Avant une fusion",
      "before-import": "Avant un import de données",
    },
  },
  sync: {
    title: "Synchronisation",
    demo: "La démo n’est jamais synchronisée.",
    hint: "Gardez le même portefeuille sur votre téléphone et votre ordinateur, par votre propre wifi. Les données vont directement d’un appareil à l’autre, chiffrées : ni serveur, ni compte. Associez-les une fois, puis un seul bouton suffit.",
    device: "Appareil",
    last: "Dernière synchronisation",
    never: "Jamais",
    start: "Synchroniser",
    with: (device) => `Synchroniser avec ${device}`,
    keepOpen:
      "Les deux appareils doivent être sur le même wifi avec l’application ouverte, et au premier plan sur un téléphone.",
    unreachable:
      "Vos autres appareils ne peuvent pas lancer de synchronisation avec celui-ci.",
    rename: "Renommer cet appareil",
    forget: "Oublier cet appareil ?",
    forgetLabel: "Oublier",
    forgetText: (device) =>
      `« ${device} » n’aura plus accès à celui-ci. Ce qu’il a déjà reçu y reste. Pour synchroniser à nouveau, il faudra associer encore les deux appareils.`,
    pair: "Associer un appareil",
    pairHint:
      "Sur l’autre appareil, sur le même wifi, ouvrez Réglages > Synchronisation > Associer un appareil. Scannez ensuite son code QR avec un téléphone, ou saisissez le code écrit de l’un sur l’autre, dans le sens le plus pratique.",
    scan: "Scanner le code de l’autre appareil",
    scanHint: "Placez le code QR affiché par l’autre appareil dans le cadre.",
    camera: "Image de l’appareil photo",
    foreignCode:
      "Ce code QR ne vient pas de cette application. Visez celui que l’autre appareil affiche dans Associer un appareil.",
    qr: "Code QR de cet appareil, à scanner avec l’autre",
    code: "Code de cet appareil, valable 10 minutes",
    newCode: "Afficher un nouveau code",
    address: "Adresse de cet appareil, à changer si l’autre ne le trouve pas",
    otherCode: "Ou le code écrit affiché par l’autre appareil",
    enter: "Associer",
    otherVersion:
      "Un autre appareil a essayé avec une version qui ne correspond pas. Installez la même version de l’application sur les deux.",
    paired: (device) => `Associé à ${device}`,
    pairedText: "Les deux appareils se reconnaissent maintenant.",
    pairedMerge:
      "La synchronisation réunit ce que contient chacun. Si les deux portefeuilles ont été commencés séparément, les comptes et les actifs de même nom seront en double : importez plutôt d’abord une sauvegarde de l’un sur l’autre.",
    notYours:
      "Si cet appareil n’est pas le vôtre, oubliez-le dans Réglages > Synchronisation.",
    now: "Synchroniser maintenant",
    later: "Plus tard",
    running: (device) => `Synchronisation avec ${device}.`,
    asked: (device) => `${device} se synchronise avec cet appareil.`,
    steps: {
      connecting: "Connexion…",
      searching: "Recherche sur le réseau…",
      preparing: "Préparation des données…",
      exchanging: "Envoi et réception…",
      merging: "Fusion…",
    },
    done: (device) => `Synchronisé avec ${device}`,
    changed: (counts) => `Reçu sur cet appareil : ${counts}.`,
    onlyPrices: "Seuls des cours et des taux automatiques ont été reçus.",
    nothing: "Cet appareil avait déjà tout.",
    problems: (count) =>
      count > 1
        ? `${String(count)} points à corriger sont dans les détails.`
        : "Un point à corriger est dans les détails.",
    sameTags:
      "Des étiquettes portent le même nom : réunissez-les dans Réglages.",
    failed: (device) => `La synchronisation avec ${device} s’est arrêtée.`,
    received:
      "Voici ce que cet appareil a reçu. Pour revenir en arrière, restaurez la sauvegarde automatique « Avant une fusion » de ce moment. La synchronisation suivante le ramènerait : corrigez d’abord sur l’autre appareil ce dont vous ne voulez pas.",
    lookalikes: (names) =>
      `Ces éléments existent en double, sans doute parce que les deux portefeuilles ont été commencés séparément : ${names}. Ils peuvent compter deux fois. Gardez-en un de chaque et supprimez l’autre, ou annulez la synchronisation puis importez la sauvegarde d’un appareil sur l’autre.`,
  },
  merge: {
    file: "Fusionner une sauvegarde",
    other: (name) => `Fusionner les données de ${name}`,
    hint: "Fusionner une sauvegarde garde ce portefeuille et y ajoute ce que l’autre appareil ou l’autre application contient. Si le même élément a été modifié des deux côtés, la modification la plus récente gagne. Vous voyez d’abord ce qui change.",
    title: "Fusionner cette sauvegarde ?",
    confirm: "Fusionner",
    comparing: "Comparaison…",
    text: "Pour chaque élément, la modification la plus récente gagne, suppressions comprises. Le portefeuille actuel est d’abord ajouté aux sauvegardes automatiques. La sauvegarde elle-même ne change pas : pour avoir la même chose des deux côtés, fusionnez aussi dans l’autre sens.",
    nothing: "Rien à fusionner : ce portefeuille contient déjà tout.",
    done: "La sauvegarde est fusionnée",
    doneText:
      "Voici ce qui a changé. Pour revenir en arrière, restaurez la dernière sauvegarde automatique.",
    ahead: (time) =>
      `La dernière modification de cette sauvegarde est datée du ${time}, un moment encore à venir sur cet appareil. L’une des deux horloges est fausse : la modification qui gagne n’est donc pas forcément la plus récente. Vérifiez la date et l’heure des deux appareils.`,
    lookalikes: (names) =>
      `Ces éléments existent séparément des deux côtés, sans doute parce que les deux portefeuilles ont été commencés chacun de leur côté : ${names}. Ils resteront séparés et peuvent compter deux fois. Si vous voulez un seul portefeuille, annulez, puis importez plutôt la sauvegarde d’un appareil sur l’autre.`,
    sameTags: (names) =>
      `Ces étiquettes portent le même nom mais restent séparées : ${names}. Vous pouvez les réunir dans Réglages.`,
    counts: {
      account: "Comptes",
      asset: "Actifs",
      transaction: "Transactions",
      income: "Dividendes et intérêts",
      cash: "Espèces",
      item: "Biens et dettes",
      item_value: "Valeurs des biens et dettes",
      split: "Fractionnements",
      price: "Cours saisis à la main",
      rate: "Taux de change saisis à la main",
      link: "Liens avec une source",
      answer: "Fractionnements ignorés, réponses sur les dividendes",
      alert: "Alertes",
      watched: "Actifs suivis",
      tag: "Étiquettes",
      tagged: "Étiquettes posées sur des actifs, transactions et revenus",
      note: "Notes des comptes et des actifs",
      fetched: "Cours, taux et événements automatiques",
    },
    counted: {
      added: (count) => `${String(count)} ${count > 1 ? "ajouts" : "ajout"}`,
      replaced: (count) =>
        `${String(count)} ${count > 1 ? "remplacements" : "remplacement"}`,
      deleted: (count) =>
        `${String(count)} ${count > 1 ? "suppressions" : "suppression"}`,
      brought_back: (count) =>
        `${String(count)} ${count > 1 ? "supprimés d’un côté mais gardés" : "supprimé d’un côté mais gardé"}`,
    },
    changes: "Remplacés, supprimés ou gardés",
    kinds: {
      account: "Compte",
      asset: "Actif",
      transaction: "Transaction",
      income: "Revenu",
      cash: "Espèces",
      item: "Bien ou dette",
      item_value: "Valeur",
      split: "Fractionnement",
      price: "Cours",
      rate: "Taux de change",
      link: "Lien avec une source",
      alert: "Alerte",
      tag: "Étiquette",
      note: "Note",
    },
    effects: {
      added: "Ajouté",
      replaced: "Remplacé",
      deleted: "Supprimé de l’autre côté",
      brought_back:
        "Supprimé d’un côté, mais modifié plus tard ou encore utilisé de l’autre : il reste",
    },
    instead: (now, before) => `${now} au lieu de ${before}`,
    none: "rien",
    source: "Source",
    problems: "À corriger",
    problemsAfter: "À corriger après la fusion",
    twoBalances: (account, currency, date) =>
      `« ${account} » a deux soldes connus différents en ${currency} le ${date}. Corrigez ou supprimez l’un des deux dans Comptes.`,
    heldAndShort: (asset, account, date) =>
      `Le ${date}, « ${account} » aurait à la fois des unités détenues et des unités vendues à découvert de ${asset}. Corrigez ou supprimez une de ces transactions.`,
    twoSplits: (asset, first, second) =>
      `${asset} a le même fractionnement le ${first} et le ${second}. Si c’est un seul fractionnement saisi deux fois, supprimez l’un des deux.`,
    twoCurrencies: (asset) =>
      `La devise de ${asset} a été changée d’un seul côté. Ses cours automatiques viennent de l’autre côté, dans l’ancienne devise, et ses résultats sont faux : vérifiez sa devise, puis choisissez à nouveau la source de ses cours.`,
    twice: {
      transaction: (account, count) =>
        `« ${account} » : ${count > 1 ? `${String(count)} transactions identiques ont été saisies des deux côtés et comptent` : "une transaction identique a été saisie des deux côtés et compte"} deux fois. Supprimez ce qui est en double.`,
      income: (account, count) =>
        `« ${account} » : ${count > 1 ? `${String(count)} dividendes ou intérêts identiques ont été saisis des deux côtés et comptent` : "un dividende ou intérêt identique a été saisi des deux côtés et compte"} deux fois. Supprimez ce qui est en double.`,
      cash: (account, count) =>
        `« ${account} » : ${count > 1 ? `${String(count)} dépôts ou retraits identiques ont été saisis des deux côtés et comptent` : "un dépôt ou retrait identique a été saisi des deux côtés et compte"} deux fois. Supprimez ce qui est en double.`,
    },
  },
  errors: {
    title: "Impossible d’ouvrir le portefeuille",
    unexpected: "Une erreur inattendue s’est produite. Rien n’a été modifié.",
    field: {
      invalid: (field) => `${field} : cette valeur n’est pas valide.`,
      ambiguous_number: (field) =>
        `${field} : ce nombre peut se lire de plusieurs façons. Utilisez un seul séparateur décimal, et seulement des espaces entre les milliers, par exemple 1234,5 ou 1\u202f234,5.`,
      not_positive: (field) =>
        `${field} : saisissez une valeur supérieure à zéro.`,
      negative: (field) => `${field} : saisissez zéro ou plus.`,
    },
    oversell: (asset, account, date) =>
      `Le ${date}, la vente de ${asset} dépasserait la quantité détenue dans « ${account} ». Ajoutez l’achat ou le fractionnement qui manque, ou corrigez ou supprimez une vente.`,
    over_buy_back: (asset, account, date) =>
      `Le ${date}, le rachat de ${asset} dépasserait la quantité vendue à découvert dans « ${account} ». Ajoutez la vente à découvert ou le fractionnement qui manque, ou corrigez ou supprimez un rachat.`,
    buy_while_short: (asset, account, date) =>
      `Le ${date}, ${asset} est vendu à découvert dans « ${account} ». Pour rendre ces unités, choisissez « Rachat à découvert ». Un achat n’est possible qu’une fois tout racheté.`,
    short_while_held: (asset, account, date) =>
      `Le ${date}, « ${account} » détient déjà ${asset}. Pour vendre ce que vous détenez, choisissez « Vente ». Une vente à découvert n’est possible qu’une fois tout vendu.`,
    partlySaved: {
      records: {
        account: "Le compte est enregistré",
        asset: "L’actif est enregistré",
        transaction: "La transaction est enregistrée",
        income: "Le revenu est enregistré",
      },
      parts: { tags: "ses étiquettes", note: "sa note" },
      tagGone:
        "Une des étiquettes choisies a été supprimée entre-temps : retirez-la, puis tapez son nom si vous voulez la créer à nouveau.",
      text: (record, missing) =>
        `${record}, mais pas ${missing.join(" ni ")}. Vous pouvez enregistrer à nouveau.`,
    },
    missingData: "Il manque des cours ou des taux de change.",
    notFound: "Cet élément n’existe plus.",
    accountInUse:
      "Ce compte a des transactions, des dividendes, des intérêts ou des espèces. Supprimez-les d’abord.",
    assetInUse:
      "Cet actif a des transactions, des dividendes ou des intérêts. Supprimez-les d’abord.",
    dateTaken: (date) => `Il y a déjà un fractionnement le ${date}.`,
    balanceTaken: (date) =>
      `Ce compte a déjà un solde connu dans cette devise le ${date}. Modifiez-le plutôt.`,
    twoBalances: (date) =>
      `Deux soldes d’espèces différents sont connus le ${date}. Corrigez ou supprimez l’un des deux dans les comptes.`,
    malformedTable: (line) =>
      `Ce fichier ne se lit pas comme un tableau à partir de la ligne ${line} : il manque peut-être la fin d’un guillemet ou d’une ligne.`,
    listingCurrency: (currency: string) =>
      `Les cours de cette source sont en ${currency}, pas dans la devise de l’actif. Choisissez une autre cotation.`,
    clocksDiffer: (minutes, isAhead) =>
      `L’horloge de l’autre appareil a ${String(minutes)} minutes ${isAhead ? "d’avance" : "de retard"} sur celle-ci : la modification la plus récente pourrait perdre. Réglez la date et l’heure automatiques sur les deux, puis réessayez. Rien n’a changé.`,
    simple: {
      offline:
        "La source est injoignable. Vérifiez la connexion à Internet. Les cours connus restent utilisés.",
      throttled:
        "La source a reçu trop de demandes. Réessayez dans quelques minutes.",
      source_unavailable:
        "La source rencontre un problème. Réessayez plus tard.",
      source_changed:
        "La source a répondu de façon inattendue : son format a peut-être changé. Aucun cours n’a été enregistré.",
      listing_not_found:
        "La source ne connaît plus ce symbole. Changez la source de l’actif.",
      price_too_old:
        "La source ne donne que les cours de la dernière année pour cet actif.",
      in_future: "Ce moment est encore à venir.",
      no_rate: "Le taux de change de ce jour manque.",
      no_browser: "Aucun navigateur n’a pu être ouvert.",
      no_prices: "La source n’a pas de cours récent pour cet actif.",
      empty_name: "Saisissez un nom.",
      invalid_tag:
        "Le nom d’une étiquette a au plus 60 caractères, sans point-virgule.",
      tag_name_taken: "Une autre étiquette porte déjà ce nom.",
      too_many_tags:
        "Il y a trop d’étiquettes : au plus 1 000, et 100 par élément.",
      note_too_long: "Cette note dépasse 2 000 caractères.",
      invalid_period: "La période se termine avant de commencer.",
      tax_above_gross: "L’impôt retenu dépasse le montant brut.",
      overflow: "Ces nombres sont trop grands pour le calcul.",
      currency_in_use: "Cet actif a des montants enregistrés.",
      currency_linked:
        "Dissociez d’abord cet actif de sa source : ses cours arrivent dans cette devise.",
      newer_schema:
        "Les données ont été écrites par une version plus récente de l’application. Mettez l’application à jour pour les ouvrir. Le fichier n’a pas été modifié.",
      corrupt:
        "Le fichier de données est endommagé ou n’est pas un portefeuille. Il n’a pas été modifié : restaurez une sauvegarde, ou déplacez le fichier pour repartir de zéro.",
      store_unavailable:
        "Le fichier de données ne peut pas être lu ou créé. Vérifiez l’espace disque et les droits d’accès au dossier de données de l’application.",
      database:
        "Les données n’ont pas pu être lues ou enregistrées. Rien n’a été modifié.",
      demo: "Ce n’est pas disponible dans la démo.",
      not_a_backup: "Ce fichier n’est pas une sauvegarde de portefeuille.",
      backup_newer:
        "Cette sauvegarde vient d’une version plus récente de l’application. Mettez l’application à jour pour l’importer.",
      backup_damaged:
        "Cette sauvegarde est endommagée ou contient des données incohérentes. Elle ne peut pas être importée.",
      backup_too_large:
        "Ce fichier est trop grand pour être une sauvegarde de portefeuille.",
      backup_too_costly:
        "Vérifier le mot de passe de cette sauvegarde demande plus de mémoire qu’un téléphone ne peut en donner. Exportez-la à nouveau depuis cette application.",
      password_needed: "Cette sauvegarde demande un mot de passe.",
      wrong_password: "Ce n’est pas le bon mot de passe.",
      id_taken:
        "Un autre élément a le même identifiant. Fermez cette fenêtre et recommencez la saisie.",
      same_cash:
        "Choisissez un autre compte ou une autre devise pour l’argent reçu.",
      later_values:
        "Une valeur plus récente compterait de nouveau. Choisissez un jour plus tard, ou supprimez d’abord cette valeur.",
      passwords_differ: "Les deux mots de passe sont différents.",
      file_unreadable:
        "Le fichier ne peut pas être lu. Vérifiez qu’il existe encore et qu’il reste de la place sur l’appareil.",
      not_a_table:
        "Ce fichier n’est ni un tableau en texte (CSV), ni un export de cette application. Enregistrez d’abord une feuille de calcul en CSV.",
      table_too_large:
        "Ce fichier est trop grand. Il peut avoir au plus 50 000 lignes, 2 millions de cellules et 20 Mo.",
      export_newer:
        "Ce fichier vient d’une version plus récente de l’application. Mettez l’application à jour pour l’importer.",
      outdated:
        "Le portefeuille ou les choix ont changé entre-temps. Vérifiez à nouveau les lignes.",
      no_date_column: "Choisissez la colonne de la date.",
      other_interrupted:
        "L’autre application a été arrêtée au milieu d’une modification. Ouvrez-la une fois pour qu’elle répare ses données, puis réessayez.",
      checks_not_scheduled:
        "Le système n’a pas accepté le changement : les vérifications quand l’application est fermée ne sont pas en place. Les alertes restent vérifiées quand elle est ouverte.",
      file_not_written:
        "Le fichier n’a pas pu être enregistré. Choisissez un autre dossier, ou vérifiez l’espace libre.",
      no_network:
        "Cet appareil n’a pas de réseau local utilisable. Connectez-le à votre wifi. Un réseau en IPv6 seulement ne convient pas.",
      ports_taken:
        "Les ports réseau de la synchronisation sont déjà pris sur cet appareil. Fermez l’autre instance de l’application, puis réessayez.",
      device_not_found:
        "L’autre appareil ne répond pas. Vérifiez que les deux sont sur le même wifi, pas un réseau invité, et que l’application y est ouverte. Un pare-feu peut bloquer un des deux sens : essayez depuis l’autre appareil. Si cela ne suffit pas, mettez à jour l’application sur les deux, ou associez-les à nouveau : l’autre a peut-être oublié celui-ci.",
      code_refused:
        "L’autre appareil a refusé ce code. Il a peut-être expiré : saisissez celui qu’il affiche maintenant.",
      code_incomplete: "Ce code n’est pas complet.",
      code_mistyped:
        "Ce code contient une faute de frappe. Comparez-le à celui qui est affiché.",
      camera_refused:
        "L’appareil photo n’est pas autorisé. Saisissez le code écrit de l’autre appareil, ou autorisez l’appareil photo pour cette application dans les réglages d’Android.",
      camera_missing:
        "Aucun appareil photo n’a été trouvé. Saisissez le code écrit de l’autre appareil.",
      camera_failed:
        "L’appareil photo ne répond pas, peut-être parce qu’une autre application l’utilise. Réessayez, ou saisissez le code écrit de l’autre appareil.",
      not_a_code: "Ce n’est pas un code d’association.",
      code_other_version:
        "Ce code vient d’une autre version. Installez la même version de l’application sur les deux appareils.",
      same_device:
        "C’est le code de cet appareil. Saisissez-le sur l’autre, ou saisissez ici celui que l’autre affiche.",
      pairing_expired: "Le code a expiré.",
      pairing_attempts:
        "Trop de codes erronés ont été essayés : celui-ci n’est plus valable.",
      pairing_interrupted:
        "La connexion a été interrompue pendant l’association.",
      device_forgotten:
        "L’autre appareil ne reconnaît plus celui-ci. Associez-les à nouveau.",
      sync_busy: "Une synchronisation est déjà en cours sur cet appareil.",
      peer_busy: "L’autre appareil est occupé. Réessayez dans un instant.",
      peer_stopped:
        "Elle a été arrêtée sur l’autre appareil. Rien n’a changé sur celui-ci.",
      sync_cancelled: "Annulé. Rien n’a changé sur cet appareil.",
      sync_interrupted:
        "La connexion a été interrompue. Rien n’a changé sur cet appareil. Réessayez : cela complète aussi l’autre.",
      update_this_device:
        "L’application de cet appareil est plus ancienne. Mettez-la à jour, puis réessayez. Rien n’a changé.",
      update_other_device:
        "L’application de l’autre appareil est plus ancienne. Mettez-la à jour, puis réessayez. Rien n’a changé.",
      update_both_devices:
        "Les deux versions de l’application ne correspondent pas. Mettez à jour les deux, puis réessayez. Rien n’a changé.",
      peer_data:
        "Ce que l’autre appareil a envoyé est inutilisable. Rien n’a changé sur celui-ci.",
      replaced_meanwhile:
        "Une sauvegarde a été restaurée pendant la synchronisation : rien n’a été fusionné sur cet appareil. Réessayez.",
      sync_failed:
        "La synchronisation a échoué. Rien n’a changé sur cet appareil.",
    },
  },
};
