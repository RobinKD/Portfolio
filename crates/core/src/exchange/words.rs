//! Words that banks, brokers and spreadsheets use, in English and French. They only propose a
//! reading, which the user sees and can change.

use super::entry::{EventKind, Field};
use crate::domain::{AssetKind, Currency};

/// For each field, from the most to the least telling name. They are written as [`fold`] gives them.
const COLUMNS: [(Field, &[&str]); 15] = [
    (
        Field::Date,
        &[
            "date",
            "trade date",
            "transaction date",
            "date operation",
            "date d operation",
            "date de l operation",
            "operation date",
            "date d execution",
            "execution date",
            "date time",
            "datetime",
            "date heure",
            "date et heure",
        ],
    ),
    (Field::Time, &["time", "heure", "trade time"]),
    (
        Field::Kind,
        &[
            "type",
            "transaction type",
            "type d operation",
            "type operation",
            "type de transaction",
            "operation",
            "sens",
            "side",
            "action",
            "activity type",
            "activity",
            "nature",
        ],
    ),
    (
        Field::Account,
        &[
            "account",
            "compte",
            "account name",
            "nom du compte",
            "portefeuille",
            "portfolio",
        ],
    ),
    (
        Field::Asset,
        &[
            "asset",
            "actif",
            "name",
            "nom",
            "security",
            "security name",
            "instrument",
            "instrument name",
            "titre",
            "product",
            "produit",
            "libelle",
            "designation",
            "description",
            "label",
        ],
    ),
    (
        Field::Symbol,
        &["symbol", "symbole", "ticker", "mnemonique", "mnemo"],
    ),
    (Field::Isin, &["isin", "code isin", "isin code"]),
    (
        Field::Quantity,
        &[
            "quantity",
            "quantite",
            "qty",
            "qte",
            "units",
            "unites",
            "shares",
            "no of shares",
            "nombre de titres",
            "nombre de parts",
            "parts",
            "nombre",
        ],
    ),
    (
        Field::Price,
        &[
            "price",
            "prix",
            "unit price",
            "prix unitaire",
            "price per share",
            "price share",
            "execution price",
            "cours d execution",
            "cours",
        ],
    ),
    (
        Field::Amount,
        &[
            "amount",
            "montant",
            "gross amount",
            "montant brut",
            "total",
            "total amount",
            "montant total",
            "net amount",
            "montant net",
        ],
    ),
    (
        Field::Currency,
        &[
            "currency",
            "devise",
            "ccy",
            "price currency",
            "devise du prix",
        ],
    ),
    (
        Field::Fee,
        &[
            "fee",
            "fees",
            "frais",
            "commission",
            "commissions",
            "courtage",
            "frais de courtage",
        ],
    ),
    (Field::FeeCurrency, &["fee currency", "devise des frais"]),
    (
        Field::Tax,
        &[
            "tax",
            "impot",
            "impot retenu",
            "withholding tax",
            "retenue a la source",
        ],
    ),
    (
        Field::Note,
        &[
            "note",
            "notes",
            "comment",
            "comments",
            "commentaire",
            "memo",
        ],
    ),
];

const KINDS: [(EventKind, &[&str]); 13] = [
    (
        EventKind::Buy,
        &[
            "buy",
            "achat",
            "bought",
            "purchase",
            "achat comptant",
            "achat au comptant",
            "market buy",
            "limit buy",
            "souscription",
        ],
    ),
    (
        EventKind::Sell,
        &[
            "sell",
            "vente",
            "sold",
            "sale",
            "vente comptant",
            "vente au comptant",
            "market sell",
            "limit sell",
        ],
    ),
    (
        EventKind::ShortSell,
        &[
            "short sell",
            "sell short",
            "short sale",
            "short selling",
            "sold short",
            "short",
            "vente a decouvert",
            "vad",
            "vente vad",
        ],
    ),
    // Not "rachat" alone, which is also the sale of units of a fund.
    (
        EventKind::BuyBack,
        &[
            "buy back",
            "buyback",
            "buy to cover",
            "bought to cover",
            "cover",
            "short cover",
            "rachat a decouvert",
            "rachat de vente a decouvert",
            "rachat vad",
        ],
    ),
    (
        EventKind::BorrowFee,
        &[
            "borrow fee",
            "borrowing fee",
            "stock borrow fee",
            "short borrow fee",
            "stock loan fee",
            "frais d emprunt",
            "frais d emprunt de titres",
        ],
    ),
    (
        EventKind::OwedDividend,
        &[
            "owed dividend",
            "dividend owed",
            "short dividend",
            "dividend on short",
            "dividende du",
            "dividende du au preteur",
            "dividende sur vente a decouvert",
        ],
    ),
    (
        EventKind::Dividend,
        &[
            "dividend",
            "dividende",
            "dividends",
            "dividendes",
            "cash dividend",
        ],
    ),
    (EventKind::Interest, &["interest", "interet", "interets"]),
    (EventKind::Deposit, &["deposit", "depot", "versement"]),
    (EventKind::Withdrawal, &["withdrawal", "retrait"]),
    (EventKind::Balance, &["balance", "solde", "solde connu"]),
    (EventKind::Value, &["value"]),
    (
        EventKind::Split,
        &["split", "fractionnement", "stock split"],
    ),
];

const ASSET_KINDS: [(AssetKind, &[&str]); 3] = [
    (
        AssetKind::Stock,
        &["stock", "stocks", "action", "actions", "share", "equity"],
    ),
    (AssetKind::Etf, &["etf", "etfs", "tracker"]),
    (
        AssetKind::Crypto,
        &["crypto", "cryptocurrency", "cryptomonnaie"],
    ),
];

/// The words of a text, in lower case and without accents, separated by one space.
pub(super) fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            '\u{e0}'..='\u{e5}' => folded.push('a'),
            '\u{e7}' => folded.push('c'),
            '\u{e8}'..='\u{eb}' => folded.push('e'),
            '\u{ec}'..='\u{ef}' => folded.push('i'),
            '\u{f2}'..='\u{f6}' => folded.push('o'),
            '\u{f9}'..='\u{fc}' => folded.push('u'),
            c if c.is_alphanumeric() => folded.push(c),
            _ => folded.push(' '),
        }
    }
    let words: Vec<_> = folded.split_whitespace().collect();
    words.join(" ")
}

/// The fields that the names of the columns tell, each with its column.
pub(super) fn columns(header: &[String]) -> Vec<(Field, usize)> {
    let names: Vec<_> = header
        .iter()
        .map(|name| without_currency(&fold(name)))
        .collect();
    let mut found: Vec<(Field, usize)> = Vec::new();
    // The names of an export of this application come first: one such as "asset" could be
    // something else in the lists.
    let own = Field::ALL.map(|field| (field, fold(field.code())));
    let own = own.iter().map(|(field, name)| (*field, name.as_str()));
    let known = COLUMNS.iter().flat_map(|(field, names)| {
        let names = names.iter();
        names.map(|name| (*field, *name))
    });
    for (field, name) in own.chain(known) {
        if found.iter().any(|(other, _)| *other == field) {
            continue;
        }
        let is_free = |column: &usize| found.iter().all(|(_, other)| other != column);
        let mut columns = names.iter().enumerate().filter(|(_, other)| *other == name);
        if let Some((column, _)) = columns.find(|(column, _)| is_free(column)) {
            found.push((field, column));
        }
    }
    // An income needs its amount before tax.
    if found.iter().any(|(field, _)| *field == Field::Tax) {
        found.retain(|&(field, column)| {
            field != Field::Amount || !header.get(column).is_some_and(|name| is_net(name))
        });
    }
    found
}

/// Whether an amount is what was really paid or received.
pub(super) fn is_net(column: &str) -> bool {
    fold(column).split(' ').any(|word| word == "net")
}

/// "Prix (EUR)" is a price too.
fn without_currency(name: &str) -> String {
    let mut words: Vec<_> = name.split(' ').collect();
    while words.len() > 1 && matches!(words.last(), Some(&("eur" | "usd" | "euros" | "en"))) {
        words.pop();
    }
    words.join(" ")
}

pub(super) fn kind(text: &str) -> Option<EventKind> {
    find(&KINDS, &fold(text))
}

pub(super) fn asset_kind(text: &str) -> Option<AssetKind> {
    AssetKind::from_code(text).or_else(|| find(&ASSET_KINDS, &fold(text)))
}

pub(super) fn currency(text: &str) -> Option<Currency> {
    match text.trim().to_uppercase().as_str() {
        "EUR" | "\u{20ac}" | "EURO" | "EUROS" => Some(Currency::Eur),
        "USD" | "$" | "US$" | "$US" | "US DOLLAR" => Some(Currency::Usd),
        _ => None,
    }
}

/// The currency that the name of a column gives, unless it has two.
pub(super) fn currency_in(name: &str) -> Option<Currency> {
    let words = name.split(|c: char| !(c.is_alphanumeric() || "\u{20ac}$".contains(c)));
    let mut found = words.filter_map(currency);
    let first = found.next()?;
    found.all(|other| other == first).then_some(first)
}

fn find<T: Copy>(words: &[(T, &[&str])], text: &str) -> Option<T> {
    let found = words.iter().find(|(_, words)| words.contains(&text));
    found.map(|(value, _)| *value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_columns_of_common_headers() {
        let proposed = |header: &[&str]| {
            let header: Vec<_> = header.iter().map(|&name| name.to_owned()).collect();
            let mut found = columns(&header);
            found.sort_by_key(|(_, column)| *column);
            found
        };
        assert_eq!(
            proposed(&[
                "Date opération",
                "Libellé",
                "Qté",
                "Cours (EUR)",
                "Montant net",
                "?"
            ]),
            [
                (Field::Date, 0),
                (Field::Asset, 1),
                (Field::Quantity, 2),
                (Field::Price, 3),
                (Field::Amount, 4),
            ]
        );
        // One column for each field, and the most telling one.
        assert_eq!(
            proposed(&[
                "Description",
                "Name",
                "Date",
                "Trade date",
                "Total",
                "Amount"
            ]),
            [(Field::Asset, 1), (Field::Date, 2), (Field::Amount, 5)]
        );
        assert_eq!(
            proposed(&["Date", "Montant net", "Imp\u{f4}t"]),
            [(Field::Date, 0), (Field::Tax, 2)]
        );
        let own: Vec<_> = Field::ALL.iter().map(|field| field.code()).collect();
        assert_eq!(proposed(&own).len(), Field::ALL.len());
    }

    #[test]
    fn finds_the_kinds_in_both_languages() {
        assert_eq!(kind("ACHAT"), Some(EventKind::Buy));
        assert_eq!(kind(" Vente au comptant "), Some(EventKind::Sell));
        assert_eq!(kind("Intérêts"), Some(EventKind::Interest));
        assert_eq!(kind("Achat annulé"), None);
        assert_eq!(kind("Vente à découvert"), Some(EventKind::ShortSell));
        assert_eq!(kind("Buy to cover"), Some(EventKind::BuyBack));
        assert_eq!(kind("Frais d'emprunt"), Some(EventKind::BorrowFee));
        assert_eq!(kind("Dividende dû"), Some(EventKind::OwedDividend));
        assert_eq!(kind("Rachat"), None);
        assert_eq!(asset_kind("Actions"), Some(AssetKind::Stock));
        assert_eq!(currency(" € "), Some(Currency::Eur));
        assert_eq!(currency("GBP"), None);
        for (name, currency) in [
            ("Frais (EUR)", Some(Currency::Eur)),
            ("Prix en $", Some(Currency::Usd)),
            ("Rate EUR/USD", None),
            ("Montant", None),
        ] {
            assert_eq!(currency_in(name), currency, "{name}");
        }
    }
}
