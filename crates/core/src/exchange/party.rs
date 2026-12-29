//! The accounts, assets and manual items a file talks about, and which of the portfolio they are.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    choices::{Choices, Target},
    entry::{Entry, Field},
    event::{Cause, Refusal, entry_currency},
    known::Known,
    plan::{PartyFound, Status},
    text::one_line,
    words,
};
use crate::domain::{
    Account, AccountId, Asset, AssetId, Currency, ItemKind, ManualItem, ManualItemId, Name,
};

/// Longer names would fill the screen.
const MAX_NAME: usize = 200;

/// Texts that name something, from the surest to the least sure.
type Names = Vec<(Field, String)>;

/// What a file can bring besides its events.
pub(super) trait Entity: Sized + Clone {
    type Id: Copy + Ord + std::str::FromStr;
    /// What names it, from the surest to the least sure, starting with its identifier.
    const NAMES: &'static [Field];
    /// Its name for the user.
    const NAME: Field;

    fn random_id() -> Self::Id;
    /// Every name of every one of the portfolio.
    fn names_in(known: &Known) -> Vec<(Self::Id, Field, String)>;
    fn chosen(choices: &Choices, key: &str) -> Option<Target<Self::Id>>;
    /// `None` for the currency if neither the file nor the user tells.
    fn create(
        id: Self::Id,
        name: Name,
        currency: Option<Currency>,
        party: &Party,
        choices: &Choices,
    ) -> Result<Self, Refusal>;
}

/// An account, asset or manual item as the file describes it.
#[derive(Debug)]
pub(super) struct Party {
    names: BTreeMap<Field, String>,
    /// The surest of its names in its first row, to recognise it in the choices.
    key: String,
    /// The first text of each field, over all its rows.
    described: Entry,
    /// The first currency of its rows.
    currency: Option<Currency>,
    rows: usize,
    /// An export describes it, even without any row.
    listed: bool,
}

/// What a file describes of one sort, without repetition.
#[derive(Debug)]
pub(super) struct Parties {
    names: &'static [Field],
    all: Vec<Party>,
    index: BTreeMap<(Field, String), usize>,
}

/// Where the rows of a party go.
#[derive(Debug)]
pub(super) enum Destination<T: Entity> {
    LeaveOut,
    Existing(T::Id),
    /// What to create, or why it cannot be.
    New(T::Id, Result<T, Refusal>),
}

impl Parties {
    pub(super) const fn of<T: Entity>() -> Self {
        Self {
            names: T::NAMES,
            all: Vec::new(),
            index: BTreeMap::new(),
        }
    }

    /// Takes what an export describes.
    pub(super) fn list(&mut self, description: &Entry) {
        let party = self.find_or_add(description);
        if let Some(party) = party.and_then(|position| self.all.get_mut(position)) {
            party.listed = true;
        }
    }

    /// The position of the one that a row names, which can be new. `None` if it names none.
    pub(super) fn add(&mut self, entry: &Entry, currency: Option<Currency>) -> Option<usize> {
        let position = self.find_or_add(entry)?;
        let party = self.all.get_mut(position)?;
        party.rows += 1;
        party.currency = party.currency.or(currency);
        Some(position)
    }

    fn find_or_add(&mut self, entry: &Entry) -> Option<usize> {
        let names = self.names.iter().filter_map(|&field| {
            let text = comparable(entry.get(field)?);
            Some((field, text))
        });
        let names: Names = names.collect();
        let (field, name) = names.first()?;
        let known = self.find(&names);
        let position = known.unwrap_or(self.all.len());
        if known.is_none() {
            self.all.push(Party {
                names: BTreeMap::new(),
                key: format!("{}:{name}", field.code()),
                described: Entry::default(),
                currency: None,
                rows: 0,
                listed: false,
            });
        }
        let party = self.all.get_mut(position)?;
        party.described.complete(entry);
        for (field, name) in names {
            party.names.entry(field).or_insert_with(|| name.clone());
            self.index.entry((field, name)).or_insert(position);
        }
        Some(position)
    }

    /// The surest name that is known decides, unless an even surer one says that it is another.
    fn find(&self, names: &Names) -> Option<usize> {
        names.iter().enumerate().find_map(|(rank, name)| {
            let position = *self.index.get(name)?;
            let party = self.all.get(position)?;
            let differs = |(field, name): &(Field, String)| {
                let other = party.names.get(field);
                other.is_some_and(|other| other != name)
            };
            let surer = names.get(..rank)?;
            (!surer.iter().any(differs)).then_some(position)
        })
    }

    /// Where each one goes, in the same order: where the user chose, or to the one of the portfolio
    /// with the same name, or to a new one.
    pub(super) fn destinations<T: Entity>(
        &self,
        known: &Known,
        choices: &Choices,
    ) -> Vec<Destination<T>> {
        let names = T::names_in(known);
        let existing: BTreeSet<_> = names.iter().map(|(id, ..)| *id).collect();
        let found = self.same_in::<T>(names);
        let mut created = BTreeSet::new();
        let destination = |(party, found): (&Party, Option<T::Id>)| {
            let chosen = T::chosen(choices, &party.key).filter(|target| match target {
                Target::Existing(id) => existing.contains(id),
                Target::New | Target::LeaveOut => true,
            });
            match chosen.unwrap_or_else(|| found.map_or(Target::New, Target::Existing)) {
                Target::LeaveOut => Destination::LeaveOut,
                Target::Existing(id) => Destination::Existing(id),
                Target::New => {
                    // One deleted here before comes back with its identifier.
                    let id = T::NAMES.first().and_then(|id| party.described.get(*id));
                    let id = id.and_then(|text| text.parse().ok());
                    let id = id.filter(|id| !existing.contains(id) && created.insert(*id));
                    let id = id.unwrap_or_else(T::random_id);
                    Destination::New(id, party.create(id, choices))
                }
            }
        };
        self.all.iter().zip(found).map(destination).collect()
    }

    /// For each one, the only one of the portfolio with the same name.
    fn same_in<T: Entity>(&self, names: Vec<(T::Id, Field, String)>) -> Vec<Option<T::Id>> {
        let mut by_name = BTreeMap::<(Field, String), BTreeSet<T::Id>>::new();
        let mut named = BTreeSet::new();
        for (entity, field, name) in names {
            let key = (field, comparable(&name));
            by_name.entry(key).or_default().insert(entity);
            named.insert((entity, field));
        }
        let all_of = |field: Field, party: &Party| {
            let name = party.names.get(&field)?;
            by_name.get(&(field, name.clone()))
        };
        let only = |field: Field, party: &Party| {
            let mut entities = all_of(field, party)?.iter();
            entities
                .next()
                .filter(|_| entities.next().is_none())
                .copied()
        };
        let Some((&id, others)) = self.names.split_first() else {
            return Vec::new();
        };
        let mut found: Vec<_> = self.all.iter().map(|party| only(id, party)).collect();
        // Each identifier is another one, so a name cannot give two of them the same.
        let mut taken: BTreeSet<_> = found.iter().flatten().copied().collect();
        for (party, found) in self.all.iter().zip(&mut found) {
            if found.is_some() {
                continue;
            }
            let same = others.iter().enumerate().find_map(|(rank, &field)| {
                let entity = only(field, party)?;
                // The same name with another symbol is something else.
                let differs = |field: &Field| {
                    party.names.contains_key(field)
                        && named.contains(&(entity, *field))
                        && all_of(*field, party).is_none_or(|same| !same.contains(&entity))
                };
                let surer = others.get(..rank)?;
                (!surer.iter().any(differs)).then_some(entity)
            });
            let has_id = party.names.contains_key(&id);
            *found = same.filter(|entity| !has_id || taken.insert(*entity));
        }
        found
    }

    /// Those with a row or a description, as the user sees them.
    pub(super) fn shown<T: Entity>(
        &self,
        destinations: &[Destination<T>],
        id_text: impl Fn(&T::Id) -> String,
        kind: impl Fn(&T) -> Option<crate::domain::AssetKind>,
    ) -> Vec<PartyFound> {
        let shown = self.all.iter().zip(destinations).map(|(party, to)| {
            let text = |field| party.described.get(field).map(one_line);
            PartyFound {
                key: party.key.clone(),
                name: text(T::NAME)
                    .or_else(|| text(Field::Symbol))
                    .or_else(|| text(Field::Isin))
                    .unwrap_or_default(),
                symbol: text(Field::Symbol),
                isin: text(Field::Isin),
                rows: party.rows,
                target: match to {
                    Destination::LeaveOut => Target::<AccountId>::LeaveOut.text(),
                    Destination::New(..) => Target::<AccountId>::New.text(),
                    Destination::Existing(id) => id_text(id),
                },
                created: match to {
                    Destination::New(id, _) => Some(id_text(id)),
                    _ => None,
                },
                kind: match to {
                    Destination::New(_, Ok(new)) => kind(new),
                    _ => None,
                },
            }
        });
        shown.collect()
    }

    /// This text of each one that would be created.
    pub(super) fn texts_of_new<T: Entity>(
        &self,
        destinations: &[Destination<T>],
        field: Field,
    ) -> BTreeMap<T::Id, String> {
        let all = self.all.iter().zip(destinations);
        let texts = all.filter_map(|(party, to)| match to {
            Destination::New(id, _) => Some((*id, party.described.get(field)?.to_owned())),
            _ => None,
        });
        texts.collect()
    }

    /// What to create: what an export describes, and what the rows at these positions need.
    pub(super) fn new_ones<T: Entity>(
        &self,
        destinations: Vec<Destination<T>>,
        needed: &BTreeSet<usize>,
    ) -> Vec<T> {
        let all = self.all.iter().zip(destinations).enumerate();
        let new = all.filter_map(|(position, (party, to))| match to {
            Destination::New(_, Ok(new)) if party.listed || needed.contains(&position) => Some(new),
            _ => None,
        });
        new.collect()
    }

    /// Whether the file leaves a text to the user for one that is created.
    pub(super) fn lack<T: Entity>(&self, destinations: &[Destination<T>], field: Field) -> bool {
        let mut all = self.all.iter().zip(destinations);
        all.any(|(party, to)| {
            matches!(to, Destination::New(..)) && party.described.get(field).is_none()
        })
    }
}

impl Party {
    fn create<T: Entity>(&self, id: T::Id, choices: &Choices) -> Result<T, Refusal> {
        let names = [T::NAME, Field::Symbol, Field::Isin];
        let mut names = names
            .iter()
            .filter_map(|&field| self.name(field).transpose());
        let name = names
            .next()
            .unwrap_or(Err(Refusal::of(Cause::Missing, T::NAME)))?;
        T::create(id, name, self.currency.or(choices.currency), self, choices)
    }

    /// In one line, and refused if it is too long.
    fn name(&self, field: Field) -> Result<Option<Name>, Refusal> {
        let Some(text) = self.described.get(field).map(one_line) else {
            return Ok(None);
        };
        if text.chars().nth(MAX_NAME).is_some() {
            return Err(Refusal::of(Cause::Invalid, field));
        }
        Ok(Name::new(&text).ok())
    }

    /// The currency in this text, or else the one of its rows.
    fn currency(&self, field: Field, of_rows: Option<Currency>) -> Result<Currency, Refusal> {
        let stated = entry_currency(&self.described, field)?;
        let missing = Refusal::of(Cause::Missing, Field::Currency);
        stated.or(of_rows).ok_or(missing)
    }
}

impl<T: Entity> Destination<T> {
    pub(super) fn id(&self) -> Result<T::Id, Status> {
        match self {
            Self::LeaveOut => Err(Status::LeftOut),
            Self::Existing(id) | Self::New(id, Ok(_)) => Ok(*id),
            Self::New(_, Err(refusal)) => Err(Status::Refused(*refusal)),
        }
    }
}

impl Entity for Account {
    type Id = AccountId;
    const NAMES: &'static [Field] = &[Field::AccountId, Field::Account];
    const NAME: Field = Field::Account;

    fn random_id() -> AccountId {
        AccountId::random()
    }

    fn names_in(known: &Known) -> Vec<(AccountId, Field, String)> {
        let names = known.accounts.iter().flat_map(|account| {
            [
                (account.id, Field::AccountId, account.id.to_string()),
                (account.id, Field::Account, account.name.as_str().to_owned()),
            ]
        });
        names.collect()
    }

    fn chosen(choices: &Choices, key: &str) -> Option<Target<AccountId>> {
        choices.accounts.get(key).copied()
    }

    fn create(
        id: AccountId,
        name: Name,
        currency: Option<Currency>,
        party: &Party,
        _: &Choices,
    ) -> Result<Self, Refusal> {
        let currency = party.currency(Field::AccountCurrency, currency)?;
        Ok(Self { id, name, currency })
    }
}

impl Entity for Asset {
    type Id = AssetId;
    const NAMES: &'static [Field] = &[Field::AssetId, Field::Isin, Field::Symbol, Field::Asset];
    const NAME: Field = Field::Asset;

    fn random_id() -> AssetId {
        AssetId::random()
    }

    fn names_in(known: &Known) -> Vec<(AssetId, Field, String)> {
        known.asset_names().collect()
    }

    fn chosen(choices: &Choices, key: &str) -> Option<Target<AssetId>> {
        choices.assets.get(key).copied()
    }

    fn create(
        id: AssetId,
        name: Name,
        currency: Option<Currency>,
        party: &Party,
        choices: &Choices,
    ) -> Result<Self, Refusal> {
        let symbol = match party.name(Field::Symbol)? {
            Some(symbol) => Some(symbol),
            // It has no field of its own, and helps to find the asset at a source.
            None => party.name(Field::Isin)?,
        };
        let stated = party
            .described
            .get(Field::AssetKind)
            .and_then(words::asset_kind);
        let chosen = choices.asset_kinds.get(&party.key).copied();
        let kind = chosen.or(stated).or(choices.default_asset_kind);
        Ok(Self {
            id,
            name,
            symbol,
            kind: kind.ok_or(Refusal::of(Cause::Missing, Field::AssetKind))?,
            currency: party.currency(Field::AssetCurrency, currency)?,
        })
    }
}

impl Entity for ManualItem {
    type Id = ManualItemId;
    const NAMES: &'static [Field] = &[Field::AssetId, Field::Asset];
    const NAME: Field = Field::Asset;

    fn random_id() -> ManualItemId {
        ManualItemId::random()
    }

    fn names_in(known: &Known) -> Vec<(ManualItemId, Field, String)> {
        let names = known.items.iter().flat_map(|item| {
            [
                (item.id, Field::AssetId, item.id.to_string()),
                (item.id, Field::Asset, item.name.as_str().to_owned()),
            ]
        });
        names.collect()
    }

    fn chosen(_: &Choices, _: &str) -> Option<Target<ManualItemId>> {
        None
    }

    fn create(
        id: ManualItemId,
        name: Name,
        currency: Option<Currency>,
        party: &Party,
        _: &Choices,
    ) -> Result<Self, Refusal> {
        let kind = party.described.get(Field::AssetKind);
        let kind = kind.ok_or(Refusal::of(Cause::Missing, Field::AssetKind))?;
        let kind = ItemKind::from_code(kind);
        Ok(Self {
            id,
            name,
            kind: kind.ok_or(Refusal::of(Cause::Invalid, Field::AssetKind))?,
            currency: party.currency(Field::AssetCurrency, currency)?,
            note: party.described.get(Field::Note).map(str::to_owned),
        })
    }
}

fn comparable(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    words.join(" ").to_lowercase()
}
