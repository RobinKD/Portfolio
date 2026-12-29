//! Which assets helped or hurt over a period.

use rust_decimal::{Decimal, RoundingStrategy};

use crate::{Error, OldPrices, OldRates, Performance, Report, Result, Scope, domain::AssetId};

/// Most assets at each end of a ranking.
const LONGEST_END: usize = 5;
/// The digits on screen: a gain of less than half a cent is neither a gain nor a loss.
const SHOWN_DIGITS: u32 = 2;

/// What an asset did over the period, over all accounts of the scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankedAsset {
    pub asset: AssetId,
    /// Units were owed during the period, or something was paid for units sold short.
    pub short: bool,
    pub performance: Performance,
}

/// Something of the period without a result.
#[derive(Debug)]
pub struct Unranked {
    /// `None` for the income of the accounts themselves.
    pub asset: Option<AssetId>,
    pub error: Error,
}

/// The assets held, owed, traded or paid for during the period.
#[derive(Debug)]
pub struct Ranking {
    /// In no particular order: see [`ends`](Self::ends).
    pub assets: Vec<RankedAsset>,
    pub left_out: Vec<Unranked>,
    /// Interest that belongs to no asset, net of tax. `None` if it is left out.
    pub interest: Option<Decimal>,
    /// Sum of the net gains of the assets. `None` if it is too large.
    pub assets_gain: Option<Decimal>,
    /// Net gain of the scope, which is the one of its assets and of the interest. `None` if something
    /// is left out, or if it is too large.
    pub net_gain: Option<Decimal>,
    /// Old prices used for the end of the period, and for its start.
    pub old_prices: OldPrices,
    pub old_opening: OldPrices,
    pub old_rates: OldRates,
}

/// What the assets are compared by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankingOrder {
    NetGain,
    /// Leaves out the assets without a return.
    Return,
}

/// The two ends of a ranking. An asset is in one of the three lists only.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RankingEnds<'a> {
    /// From the best.
    pub best: Vec<&'a RankedAsset>,
    /// From the worst.
    pub worst: Vec<&'a RankedAsset>,
    /// From the best.
    pub others: Vec<&'a RankedAsset>,
}

impl RankingOrder {
    fn value(self, ranked: &RankedAsset) -> Option<Decimal> {
        match self {
            Self::NetGain => Some(ranked.performance.net_gain),
            Self::Return => ranked.performance.return_percent,
        }
    }
}

impl Ranking {
    /// The first and the last assets. With few of them, both lists would have the same ones: then only
    /// gains are among the best, and only losses among the worst.
    #[must_use]
    pub fn ends(&self, order: RankingOrder) -> RankingEnds<'_> {
        let ranked = self.assets.iter();
        let mut ranked: Vec<_> = ranked
            .filter_map(|asset| Some((order.value(asset)?, asset)))
            .collect();
        ranked.sort_by(|(value, a), (other, b)| {
            let gains = b.performance.net_gain.cmp(&a.performance.net_gain);
            // The identifier only makes the order the same every time.
            let equal = gains.then_with(|| a.asset.cmp(&b.asset));
            other.cmp(value).then(equal)
        });
        let is_few = ranked.len() < 2 * LONGEST_END;
        let shown = |value: Decimal| {
            value.round_dp_with_strategy(SHOWN_DIGITS, RoundingStrategy::MidpointAwayFromZero)
        };
        let count = |is_at_end: fn(Decimal) -> bool| {
            let values = ranked.iter().map(|&(value, _)| shown(value));
            let count = values.filter(|&value| !is_few || is_at_end(value)).count();
            count.min(LONGEST_END)
        };
        let best = count(|value| value > Decimal::ZERO);
        let worst = count(|value| value < Decimal::ZERO);
        let first_worst = ranked.len() - worst;
        let mut ends = RankingEnds::default();
        for (place, (_, asset)) in ranked.into_iter().enumerate() {
            let list = if place < best {
                &mut ends.best
            } else if place < first_worst {
                &mut ends.others
            } else {
                &mut ends.worst
            };
            list.push(asset);
        }
        ends.worst.reverse();
        ends
    }
}

impl Report {
    /// What each asset of the portfolio or of an account did over the period. The figures are those
    /// of [`performance`](Self::performance).
    pub fn ranking(&self, scope: Scope) -> Result<Ranking> {
        let mut ranking = Ranking {
            assets: Vec::new(),
            left_out: Vec::new(),
            interest: None,
            assets_gain: None,
            net_gain: None,
            old_prices: OldPrices::new(),
            old_opening: OldPrices::new(),
            old_rates: OldRates::new(),
        };
        for (asset, short) in self.active_assets(scope) {
            let own = match scope {
                Scope::Account(account) | Scope::Holding(account, _) => {
                    Scope::Holding(account, asset)
                }
                Scope::Portfolio | Scope::Asset(_) => Scope::Asset(asset),
            };
            match self.performance_with_old(own) {
                Ok((performance, mut old_rates)) => {
                    ranking.old_rates.append(&mut old_rates);
                    let closing = self.old_closing_prices(own)?.pop();
                    ranking.old_prices.extend(closing.unwrap_or_default());
                    ranking.old_opening.extend(self.old_opening_prices(own)?);
                    ranking.assets.push(RankedAsset {
                        asset,
                        short,
                        performance,
                    });
                }
                Err(error) => ranking.left_out.push(Unranked {
                    asset: Some(asset),
                    error,
                }),
            }
        }
        match self.income_of_accounts(scope) {
            Ok((performance, mut old_rates)) => {
                ranking.old_rates.append(&mut old_rates);
                ranking.interest = Some(performance.net_gain);
            }
            Err(error) => ranking.left_out.push(Unranked { asset: None, error }),
        }
        let mut gains = ranking.assets.iter().map(|a| a.performance.net_gain);
        ranking.assets_gain = gains.try_fold(Decimal::ZERO, Decimal::checked_add);
        if ranking.left_out.is_empty() {
            // Every part is known: the total can only be too large.
            ranking.net_gain = self.performance(scope).ok().map(|total| total.net_gain);
        }
        Ok(ranking)
    }
}
