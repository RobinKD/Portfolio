//! Core of the portfolio tracker: domain types, performance calculations and SQLite storage.
//!
//! No interface or network code lives here. Start with [`Store`], which records the entities of
//! [`domain`] and computes a [`Performance`]. A [`Backup`] is a checked copy of it to restore or to
//! [merge](Store::merge), and [`exchange`] reads and writes files for other applications.

mod alert;
mod allocation;
mod automatic;
mod background;
mod backup;
mod benchmark;
mod cash;
mod correction;
mod dividend;
pub mod domain;
mod error;
pub mod exchange;
mod fault;
mod file;
mod fire;
mod gain;
mod held_back;
mod manual;
mod market;
mod math;
mod merge;
mod migration;
mod mood;
mod performance;
mod position;
mod ranking;
mod rates;
mod record;
mod report;
mod risk;
mod series;
mod stamp;
mod store;
mod streak;
mod tag;
mod worth;

pub use alert::{AlertStatus, Fired, FiredAlert, Reading, Unchecked, WatchedAsset};
pub use allocation::{
    Allocation, Apart, Base, Group, GroupKey, Grouping, ShortPosition, Unvalued, UnvaluedPart,
};
pub use automatic::{AutomaticBackup, AutomaticBackups, Reason};
pub use background::{AlertNeeds, Answers};
pub use backup::{Backup, Summary};
pub use benchmark::{Compared, Comparison, ComparisonInput, Difference, LeftOut};
pub use cash::{CashBalance, CashGap, NoBalance};
pub use correction::{BlockedSale, Blockers, Edit, NewQuantity};
pub use dividend::{DividendKey, ProposedDividend, ReceivedDividend};
pub use error::{Error, Missing, Result};
pub use file::replace_file;
pub use fire::{Course, FirePlan, Simulation, WithdrawalRate, YearlyRate, yearly_expenses};
pub use gain::GainParts;
pub use market::{LateHistory, PendingSplit, PriceHistory, PriceRequest, RateRequest, Recorded};
pub use math::rounded_price;
pub use merge::{Change, Effect, Entity, Kind, Lookalike, Merge, Problem};
pub use mood::MarketMood;
pub use performance::{Performance, Period, Short};
pub use ranking::{RankedAsset, Ranking, RankingEnds, RankingOrder, Unranked};
pub use rates::OldRates;
pub use report::{OldPrices, Report, is_old_price, recent_until};
pub use risk::{
    RiskCheck, RiskFinding, RiskGap, RiskMeasure, RiskReport, RiskSettings, risk_period,
};
pub use series::{Series, SeriesInput, Trade};
pub use store::{Clock, Scope, Store, Units};
pub use streak::{InvestedMonth, Streak, Streaks};
pub use tag::{
    MAX_NOTE, MAX_TAG_NAME, MAX_TAGS, MAX_TAGS_PER_RECORD, NoteTarget, NotesByRecord, Tag, TagId,
    TagName, TagTarget, TagUse, TagsByRecord,
};
pub use worth::NetWorth;
