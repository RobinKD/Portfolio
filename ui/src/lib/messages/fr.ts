import type { Messages } from "./en";

export const fr: Messages = {
  nav: {
    label: "Rubriques",
    transactions: "Transactions",
    assets: "Actifs",
    accounts: "Comptes",
    settings: "Réglages",
  },
  actions: {
    add: "Ajouter",
    edit: "Modifier",
    delete: "Supprimer",
    save: "Enregistrer",
    cancel: "Annuler",
    retry: "Réessayer",
    of: (action, name) => `${action} : ${name}`,
  },
  loading: "Chargement…",
  fields: {
    account: "Compte",
    asset: "Actif",
    amount: "Montant",
    currency: "Devise",
    date: "Date",
    fee: "Frais",
    kind: "Type",
    name: "Nom",
    note: "Note",
    quantity: "Quantité",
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
      newer_schema:
        "Les données ont été écrites par une version plus récente de l’application. Mettez l’application à jour pour les ouvrir. Le fichier n’a pas été modifié.",
      corrupt:
        "Le fichier de données est endommagé ou n’est pas un portefeuille. Il n’a pas été modifié : restaurez une sauvegarde, ou déplacez le fichier pour repartir de zéro.",
      store_unavailable:
        "Le fichier de données ne peut pas être lu ou créé. Vérifiez l’espace disque et les droits d’accès au dossier de données de l’application.",
      database:
        "Les données n’ont pas pu être lues ou enregistrées. Rien n’a été modifié.",
    },
  },
};
