//! Commands the interface calls. They only convert values: the rules are in `portfolio-core`.
//!
//! They are marked `async` to run outside the main thread, which draws the window.

use portfolio_core::{
    Error, Scope, Store,
    domain::{Account, Asset, CashEntry, ExchangeRate, Income, PricePoint, Split, Transaction},
};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State, command};

use crate::{
    ApiError, Portfolio,
    data::{
        AccountData, AssetData, CashBalanceData, CashEntryData, CashGapData, DividendKeyData,
        IncomeData, ListedTransactionData, PriceData, RateData, ReceivedDividendData, SplitData,
        TransactionData, UnitsData, currency as parse_currency, date as parse_date, parse,
    },
    overview::{Overview, PeriodChoice, overview_of},
};

type Result<T> = std::result::Result<T, ApiError>;

#[derive(Debug, Serialize)]
pub struct AppInfo {
    name: String,
    demo: bool,
}

#[command]
pub fn app_info<R: Runtime>(app: AppHandle<R>, portfolio: State<'_, Portfolio>) -> AppInfo {
    AppInfo {
        name: app.package_info().name.clone(),
        demo: portfolio.is_demo(),
    }
}

#[command(async)]
pub fn accounts(portfolio: State<'_, Portfolio>) -> Result<Vec<AccountData>> {
    portfolio.with(|store| Ok(convert(store.accounts()?)))
}

#[command(async)]
pub fn save_account(
    portfolio: State<'_, Portfolio>,
    account: AccountData,
    is_new: bool,
) -> Result<()> {
    let account = Account::try_from(account)?;
    portfolio.with(|store| {
        if !is_new {
            return Ok(store.update_account(&account)?);
        }
        if !was_added(store.account(account.id), &account)? {
            store.add_account(&account)?;
        }
        Ok(())
    })
}

#[command(async)]
pub fn delete_account(portfolio: State<'_, Portfolio>, id: &str) -> Result<()> {
    let id = parse(id, "account")?;
    portfolio.with(|store| Ok(store.delete_account(id)?))
}

#[command(async)]
pub fn assets(portfolio: State<'_, Portfolio>) -> Result<Vec<AssetData>> {
    portfolio.with(|store| Ok(convert(store.assets()?)))
}

/// Saves an asset. A new currency on an asset with amounts is refused with
/// [`ApiError::CurrencyInUse`] until the user has confirmed it.
#[command(async)]
pub fn save_asset(
    portfolio: State<'_, Portfolio>,
    asset: AssetData,
    currency_confirmed: bool,
    is_new: bool,
) -> Result<()> {
    let asset = Asset::try_from(asset)?;
    portfolio.with(|store| {
        if is_new {
            if !was_added(store.asset(asset.id), &asset)? {
                store.add_asset(&asset)?;
            }
            return Ok(());
        }
        if !currency_confirmed
            && store.asset(asset.id)?.currency != asset.currency
            && has_amounts(store, &asset)?
        {
            return Err(ApiError::CurrencyInUse);
        }
        Ok(store.update_asset(&asset)?)
    })
}

#[command(async)]
pub fn delete_asset(portfolio: State<'_, Portfolio>, id: &str) -> Result<()> {
    let id = parse(id, "asset")?;
    portfolio.with(|store| Ok(store.delete_asset(id)?))
}

/// All transactions, by date.
#[command(async)]
pub fn transactions(portfolio: State<'_, Portfolio>) -> Result<Vec<ListedTransactionData>> {
    portfolio.with(|store| Ok(convert(store.transactions(Scope::Portfolio)?)))
}

#[command(async)]
pub fn save_transaction(
    portfolio: State<'_, Portfolio>,
    transaction: TransactionData,
    is_new: bool,
) -> Result<()> {
    let transaction = Transaction::try_from(transaction)?;
    portfolio.with(|store| {
        if !is_new {
            return Ok(store.update_transaction(&transaction)?);
        }
        if !was_added(store.transaction(transaction.id), &transaction)? {
            store.add_transaction(&transaction)?;
        }
        Ok(())
    })
}

#[command(async)]
pub fn delete_transaction(portfolio: State<'_, Portfolio>, id: &str) -> Result<()> {
    let id = parse(id, "transaction")?;
    portfolio.with(|store| Ok(store.delete_transaction(id)?))
}

/// All dividends and interest, by date.
#[command(async)]
pub fn incomes(portfolio: State<'_, Portfolio>) -> Result<Vec<IncomeData>> {
    portfolio.with(|store| Ok(convert(store.incomes(Scope::Portfolio)?)))
}

#[command(async)]
pub fn save_income(
    portfolio: State<'_, Portfolio>,
    income: IncomeData,
    is_new: bool,
) -> Result<()> {
    let income = Income::try_from(income)?;
    portfolio.with(|store| {
        if !is_new {
            return Ok(store.update_income(&income)?);
        }
        if !was_added(store.income(income.id), &income)? {
            store.add_income(&income)?;
        }
        Ok(())
    })
}

#[command(async)]
pub fn delete_income(portfolio: State<'_, Portfolio>, id: &str) -> Result<()> {
    let id = parse(id, "income")?;
    portfolio.with(|store| Ok(store.delete_income(id)?))
}

/// All known balances, deposits and withdrawals, by date.
#[command(async)]
pub fn cash_entries(portfolio: State<'_, Portfolio>) -> Result<Vec<CashEntryData>> {
    portfolio.with(|store| Ok(convert(store.cash_entries(Scope::Portfolio)?)))
}

/// Saves new entries, all of them or none: a transfer has two. Without `is_new`, replaces them.
#[command(async)]
pub fn save_cash(
    portfolio: State<'_, Portfolio>,
    entries: Vec<CashEntryData>,
    is_new: bool,
) -> Result<()> {
    let entries = entries.into_iter().map(CashEntry::try_from);
    let mut entries = entries.collect::<Result<Vec<_>>>()?;
    portfolio.with(|store| {
        if !is_new {
            return Ok(entries
                .iter()
                .try_for_each(|entry| store.update_cash(entry))?);
        }
        let mut added = Vec::new();
        for entry in &entries {
            if was_added(store.cash_entry(entry.id), entry)? {
                added.push(entry.id);
            }
        }
        entries.retain(|entry| !added.contains(&entry.id));
        Ok(store.add_cash(&entries)?)
    })
}

#[command(async)]
pub fn delete_cash(portfolio: State<'_, Portfolio>, id: &str) -> Result<()> {
    let id = parse(id, "cash")?;
    portfolio.with(|store| Ok(store.delete_cash(id)?))
}

/// Cash of the accounts today, for those with a known balance.
#[command(async)]
pub fn cash_balances(portfolio: State<'_, Portfolio>) -> Result<Vec<CashBalanceData>> {
    let today = portfolio.today();
    portfolio.with(|store| Ok(convert(store.cash_balances(today)?)))
}

/// Compares a known balance, before it is saved, with the computed one.
#[command(async)]
pub fn cash_gap(
    portfolio: State<'_, Portfolio>,
    entry: CashEntryData,
) -> Result<Option<CashGapData>> {
    let entry = CashEntry::try_from(entry)?;
    portfolio.with(|store| Ok(store.cash_gap(&entry)?.map(Into::into)))
}

/// Records proposed dividends as the user confirmed them, all of them or none.
#[command(async)]
pub fn confirm_dividends(
    portfolio: State<'_, Portfolio>,
    dividends: Vec<ReceivedDividendData>,
) -> Result<()> {
    let dividends = dividends.into_iter().map(TryInto::try_into);
    let dividends = dividends.collect::<Result<Vec<_>>>()?;
    portfolio.with(|store| Ok(store.confirm_dividends(&dividends)?))
}

/// Remembers that these proposed dividends are not wanted.
#[command(async)]
pub fn ignore_dividends(
    portfolio: State<'_, Portfolio>,
    dividends: Vec<DividendKeyData>,
) -> Result<()> {
    let dividends = dividends.into_iter().map(TryInto::try_into);
    let dividends = dividends.collect::<Result<Vec<_>>>()?;
    portfolio.with(|store| Ok(store.ignore_dividends(&dividends)?))
}

/// Units held or owed at the end of a day, to sell or buy back all of them.
#[command(async)]
pub fn held_units(
    portfolio: State<'_, Portfolio>,
    account: &str,
    asset: &str,
    date: &str,
) -> Result<UnitsData> {
    let (account, asset) = (parse(account, "account")?, parse(asset, "asset")?);
    let date = parse_date(date)?;
    portfolio.with(|store| Ok(store.units(account, asset, date)?.into()))
}

#[command(async)]
pub fn splits(portfolio: State<'_, Portfolio>, asset: &str) -> Result<Vec<SplitData>> {
    let asset = parse(asset, "asset")?;
    portfolio.with(|store| Ok(convert(store.splits(asset)?)))
}

/// Saves a split. `old_date` is the date of the one it replaces; without it, the split is new and
/// must not take the date of another.
#[command(async)]
pub fn save_split(
    portfolio: State<'_, Portfolio>,
    split: SplitData,
    old_date: Option<&str>,
) -> Result<()> {
    let split = Split::try_from(split)?;
    let old_date = old_date.map(parse_date).transpose()?;
    portfolio.with(|store| {
        if let Some(old_date) = old_date {
            return Ok(store.update_split(old_date, &split)?);
        }
        require_free_day(store, &split)?;
        Ok(store.set_split(&split)?)
    })
}

#[command(async)]
pub fn delete_split(portfolio: State<'_, Portfolio>, asset: &str, date: &str) -> Result<()> {
    let (asset, date) = (parse(asset, "asset")?, parse_date(date)?);
    portfolio.with(|store| Ok(store.delete_split(asset, date)?))
}

#[command(async)]
pub fn prices(portfolio: State<'_, Portfolio>, asset: &str) -> Result<Vec<PriceData>> {
    let asset = parse(asset, "asset")?;
    portfolio.with(|store| Ok(convert(store.prices(asset)?)))
}

/// Records a price, replacing the one of the same day.
#[command(async)]
pub fn set_price(portfolio: State<'_, Portfolio>, price: PriceData) -> Result<()> {
    let price = PricePoint::try_from(price)?;
    portfolio.with(|store| Ok(store.set_price(&price)?))
}

#[command(async)]
pub fn delete_price(portfolio: State<'_, Portfolio>, asset: &str, date: &str) -> Result<()> {
    let (asset, date) = (parse(asset, "asset")?, parse_date(date)?);
    portfolio.with(|store| Ok(store.delete_price(asset, date)?))
}

/// Gives a price entered or deleted by hand back to the source of the asset.
#[command(async)]
pub fn restore_price(portfolio: State<'_, Portfolio>, asset: &str, date: &str) -> Result<()> {
    let (asset, date) = (parse(asset, "asset")?, parse_date(date)?);
    portfolio.with(|store| Ok(store.restore_fetched_price(asset, date)?))
}

/// Days whose price was deleted by hand.
#[command(async)]
pub fn deleted_prices(portfolio: State<'_, Portfolio>, asset: &str) -> Result<Vec<String>> {
    let asset = parse(asset, "asset")?;
    let days = portfolio.with(|store| Ok(store.deleted_prices(asset)?))?;
    Ok(days.iter().map(ToString::to_string).collect())
}

#[command(async)]
pub fn exchange_rates(portfolio: State<'_, Portfolio>) -> Result<Vec<RateData>> {
    portfolio.with(|store| Ok(convert(store.exchange_rates()?)))
}

/// Records an exchange rate, replacing the one of the same day.
#[command(async)]
pub fn set_exchange_rate(portfolio: State<'_, Portfolio>, rate: RateData) -> Result<()> {
    let rate = ExchangeRate::try_from(rate)?;
    portfolio.with(|store| Ok(store.set_exchange_rate(&rate)?))
}

#[command(async)]
pub fn delete_exchange_rate(portfolio: State<'_, Portfolio>, date: &str) -> Result<()> {
    let date = parse_date(date)?;
    portfolio.with(|store| Ok(store.delete_exchange_rate(date)?))
}

/// Performance of the portfolio, of each account and of each holding.
#[command(async)]
pub fn overview(
    portfolio: State<'_, Portfolio>,
    period: PeriodChoice,
    currency: &str,
) -> Result<Overview> {
    let currency = parse_currency(currency)?;
    let today = portfolio.today();
    portfolio.with(|store| overview_of(store, &period, currency, today))
}

/// Whether a new entry was already saved, for example by a first try whose answer was lost. An entry
/// that differs is another one, which must not be replaced.
pub(crate) fn was_added<T: PartialEq>(
    existing: portfolio_core::Result<T>,
    new: &T,
) -> Result<bool> {
    match existing {
        Ok(existing) if existing == *new => Ok(true),
        Ok(_) => Err(ApiError::IdTaken),
        Err(Error::NotFound(_)) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// A new split does not replace another one.
pub(crate) fn require_free_day(store: &Store, split: &Split) -> Result<()> {
    let others = store.splits(split.asset)?;
    if others.iter().any(|other| other.date == split.date) {
        return Err(ApiError::DateTaken {
            date: split.date.to_string(),
        });
    }
    Ok(())
}

fn has_amounts(store: &Store, asset: &Asset) -> Result<bool> {
    Ok(!store.transactions(Scope::Asset(asset.id))?.is_empty()
        || !store.prices(asset.id)?.is_empty())
}

fn convert<T, U: From<T>>(entities: Vec<T>) -> Vec<U> {
    entities.into_iter().map(U::from).collect()
}
