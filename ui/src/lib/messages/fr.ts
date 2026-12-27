import type { Messages } from "./en";

export const fr: Messages = {
  nav: {
    label: "Rubriques",
    overview: "Vue d’ensemble",
    transactions: "Transactions",
    assets: "Actifs",
    accounts: "Comptes",
    rates: "Taux de change",
    settings: "Réglages",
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
    asset: "Actif",
    amount: "Montant",
    currency: "Devise",
    date: "Date",
    denominator: "Unités avant",
    fee: "Frais",
    kind: "Type",
    name: "Nom",
    note: "Note",
    numerator: "Unités après",
    password: "Mot de passe",
    password_repeated: "Répétez le mot de passe",
    price: "Cours",
    quantity: "Quantité",
    rate: "Dollars pour un euro",
    symbol: "Symbole",
    transaction: "Transaction",
    unit_price: "Prix unitaire",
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
  },
  overview: {
    period: "Période",
    periods: {
      month: "Un mois",
      year_to_date: "Depuis le 1er janvier",
      year: "Un an",
      five_years: "Cinq ans",
      all: "Depuis la première transaction",
      custom: "Personnalisée",
    },
    start: "Premier jour",
    end: "Dernier jour",
    range: (start, end) => `Du ${start} au ${end}`,
    total: "Portefeuille",
    byAccount: "Par compte",
    holdings: "Positions",
    empty: "Rien n’était détenu pendant cette période.",
    marketValue: "Valeur de marché",
    investedCapital: "Capital investi",
    netGain: "Gain net (période)",
    returnPercent: "Rendement (période)",
    realisedGain: "Gain réalisé",
    unrealisedGain: "Gain latent (depuis l’achat)",
    fees: "Frais",
    averageUnitCost: "Prix de revient unitaire",
    sellAll: "Tout vendre",
    incomplete: "Données manquantes",
    missing: "Saisissez ces données pour compléter les résultats :",
    missingPrice: (asset, date) =>
      `Cours de ${asset} le ${date}, ou le dernier avant`,
    missingRate: (date) =>
      `Taux de change EUR/USD le ${date}, ou le dernier avant`,
    enter: "Saisir",
  },
  market: {
    open: "Cours et fractionnements",
    prices: "Cours",
    noPrice: "Aucun cours pour l’instant.",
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
    addRate: "Nouveau taux de change",
    editRate: "Modifier le taux de change",
    rateHint: "Un taux du même jour est remplacé.",
    delete: "Supprimer cette valeur ?",
  },
  assets: {
    empty:
      "Aucun actif pour l’instant. Ajoutez les actions, fonds ou cryptomonnaies que vous détenez.",
    add: "Nouvel actif",
    edit: "Modifier l’actif",
    delete: "Supprimer l’actif ?",
    deleteText: (name) =>
      `« ${name} » sera supprimé avec ses fractionnements et ses cours.`,
    currency: "Changer la devise ?",
    currencyText: (from, to) =>
      `Cet actif a des transactions ou des cours. Leurs montants ne seront pas convertis : 100 ${from} deviendront 100 ${to}.`,
    currencyConfirm: "Changer la devise",
    kinds: {
      stock: "Action",
      etf: "ETF",
      crypto: "Cryptomonnaie",
      other: "Autre",
    },
  },
  transactions: {
    empty: "Aucune transaction pour l’instant.",
    needs: "Ajoutez d’abord un compte et un actif.",
    add: "Nouvelle transaction",
    edit: "Modifier la transaction",
    delete: "Supprimer la transaction ?",
    deleteText: (kind, quantity, asset, date) =>
      `${kind}, ${quantity} × ${asset}, ${date}`,
    kinds: { buy: "Achat", sell: "Vente" },
    hint: "Saisissez le prix et la quantité tels qu’ils étaient ce jour-là, même si un fractionnement a suivi.",
  },
  settings: {
    language: "Langue",
    theme: "Thème",
    system: "Système",
    light: "Clair",
    dark: "Sombre",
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
      "Créées sur cet appareil avant chaque import, et avant qu’une mise à jour change le format des données. Les 10 dernières sont gardées. Elles disparaissent avec les données de l’application : exportez aussi une sauvegarde et gardez-la ailleurs.",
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
      "before-restore": "Avant un import",
      "before-update": "Avant une mise à jour",
    },
  },
  errors: {
    title: "Impossible d’ouvrir le portefeuille",
    unexpected: "Une erreur inattendue s’est produite. Rien n’a été modifié.",
    field: {
      invalid: (field) => `${field} : cette valeur n’est pas valide.`,
      ambiguous_number: (field) =>
        `${field} : ce nombre peut se lire de plusieurs façons. Utilisez un seul séparateur décimal et aucun séparateur de milliers, par exemple 1234,5.`,
      not_positive: (field) =>
        `${field} : saisissez une valeur supérieure à zéro.`,
      negative: (field) => `${field} : saisissez zéro ou plus.`,
    },
    oversell: (asset, account, date) =>
      `Le ${date}, la vente de ${asset} dépasserait la quantité détenue dans « ${account} ».`,
    missingData: "Il manque des cours ou des taux de change.",
    notFound: "Cet élément n’existe plus.",
    accountInUse: "Ce compte a des transactions. Supprimez-les d’abord.",
    assetInUse: "Cet actif a des transactions. Supprimez-les d’abord.",
    dateTaken: (date) => `Il y a déjà un fractionnement le ${date}.`,
    simple: {
      empty_name: "Saisissez un nom.",
      invalid_period: "La période se termine avant de commencer.",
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
      passwords_differ: "Les deux mots de passe sont différents.",
      file_unreadable:
        "Le fichier ne peut pas être lu. Vérifiez qu’il existe encore et qu’il reste de la place sur l’appareil.",
      other_interrupted:
        "L’autre application a été arrêtée au milieu d’une modification. Ouvrez-la une fois pour qu’elle répare ses données, puis réessayez.",
      file_not_written:
        "La sauvegarde n’a pas pu être enregistrée. Choisissez un autre dossier, ou vérifiez l’espace libre.",
    },
  },
};
