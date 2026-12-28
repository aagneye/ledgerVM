//! Trades, read from the results of a ledger's transactions.
//!
//! For an operation that trades, Stellar lists what it was matched with: each offer and
//! each liquidity pool once, with the asset it sold, the asset it bought and both amounts.
//! Stellar calls such an entry a claim atom. This reads them from the five operations that
//! can trade, whether or not somebody else paid the transaction's fee.
//!
//! Contracts can run exchanges of their own. Those trades are not in here.

use price_journal::AssetId;
use stellar_xdr::{
    ClaimAtom, InnerTransactionResultResult, ManageBuyOfferResult, ManageSellOfferResult,
    OperationResult, OperationResultTr, PathPaymentStrictReceiveResult,
    PathPaymentStrictSendResult, TransactionResultResult, TransactionResultSet,
};

use crate::{asset_id, read, Error};

/// What one offer or one liquidity pool exchanged with a transaction.
///
/// The first three numbers say where the trade is in its ledger, counted as Stellar's
/// Horizon server does. They also count what is not a trade of this pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trade {
    /// The transaction's place in the ledger, from 1.
    pub transaction: u32,
    /// The operation's place in the transaction, from 1.
    pub operation: u32,
    /// The place among what the operation was matched with, from 0.
    pub fill: u32,
    /// In the asset's smallest unit, 10^-7. Never zero.
    pub base_amount: u64,
    /// In the asset's smallest unit, 10^-7. Never zero.
    pub quote_amount: u64,
    /// Whether the offer or the pool sold `base` for `quote`. Otherwise it bought it.
    pub base_sold: bool,
}

/// The trades of one ledger. All of them happened when it closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerTrades {
    pub ledger: u32,
    /// From the ledger's header, in milliseconds since 1970.
    pub close_time_ms: u64,
    pub trades: Vec<Trade>,
}

/// The trades of `base` and `quote` in the results of a ledger, an XDR
/// `TransactionResultSet`.
pub(crate) fn trades_in(
    ledger: u32,
    results: &[u8],
    base: &AssetId,
    quote: &AssetId,
) -> Result<Vec<Trade>, Error> {
    let set: TransactionResultSet = read(ledger, results)?;
    let mut trades = Vec::new();
    for (transaction, pair) in (1..).zip(set.results.iter()) {
        let operations = operations(&pair.result.result).ok_or(Error::Malformed(ledger))?;
        for (operation, result) in (1..).zip(operations) {
            for (fill, claim) in (0..).zip(claims(result)) {
                let (sold, sold_amount, bought, bought_amount) = match claim {
                    ClaimAtom::OrderBook(offer) => (
                        &offer.asset_sold,
                        offer.amount_sold,
                        &offer.asset_bought,
                        offer.amount_bought,
                    ),
                    ClaimAtom::LiquidityPool(pool) => (
                        &pool.asset_sold,
                        pool.amount_sold,
                        &pool.asset_bought,
                        pool.amount_bought,
                    ),
                    ClaimAtom::V0(_) => return Err(Error::OldFill(ledger)),
                };
                let assets = (&asset_id(sold), &asset_id(bought));
                let base_sold = assets == (base, quote);
                if !base_sold && assets != (quote, base) {
                    continue;
                }
                let amount =
                    |amount: i64| u64::try_from(amount).map_err(|_| Error::NegativeAmount(ledger));
                let (sold, bought) = (amount(sold_amount)?, amount(bought_amount)?);
                // There is no price without both amounts. Stellar lists an offer with two
                // zeros when it deletes one that cannot be used any more. And a path payment
                // can end with an amount so small that it buys nothing.
                if sold == 0 || bought == 0 {
                    continue;
                }
                let (base_amount, quote_amount) = match base_sold {
                    true => (sold, bought),
                    false => (bought, sold),
                };
                trades.push(Trade {
                    transaction,
                    operation,
                    fill,
                    base_amount,
                    quote_amount,
                    base_sold,
                });
            }
        }
    }
    Ok(trades)
}

/// The results of a transaction's operations, or none if it failed: then none of them had
/// an effect, whatever is listed. Nothing if a fee bump succeeded and its inside did not.
fn operations(result: &TransactionResultResult) -> Option<&[OperationResult]> {
    match result {
        TransactionResultResult::TxSuccess(operations) => Some(operations),
        // Somebody else paid the fee. The operations are listed only in the inner result.
        TransactionResultResult::TxFeeBumpInnerSuccess(inner) => match &inner.result.result {
            InnerTransactionResultResult::TxSuccess(operations) => Some(operations),
            _ => None,
        },
        _ => Some(&[]),
    }
}

/// What an operation was matched with. Nothing if it failed.
fn claims(result: &OperationResult) -> &[ClaimAtom] {
    use OperationResultTr::*;
    let OperationResult::OpInner(result) = result else {
        return &[];
    };
    match result {
        ManageSellOffer(ManageSellOfferResult::Success(success))
        | CreatePassiveSellOffer(ManageSellOfferResult::Success(success))
        | ManageBuyOffer(ManageBuyOfferResult::Success(success)) => &success.offers_claimed,
        PathPaymentStrictReceive(PathPaymentStrictReceiveResult::Success(success)) => {
            &success.offers
        }
        PathPaymentStrictSend(PathPaymentStrictSendResult::Success(success)) => &success.offers,
        ManageSellOffer(_)
        | CreatePassiveSellOffer(_)
        | ManageBuyOffer(_)
        | PathPaymentStrictReceive(_)
        | PathPaymentStrictSend(_) => &[],
        // None of these trades. They are listed one by one so that the compiler asks about
        // any operation that a later version of Stellar adds.
        CreateAccount(_)
        | Payment(_)
        | SetOptions(_)
        | ChangeTrust(_)
        | AllowTrust(_)
        | AccountMerge(_)
        | Inflation(_)
        | ManageData(_)
        | BumpSequence(_)
        | CreateClaimableBalance(_)
        | ClaimClaimableBalance(_)
        | BeginSponsoringFutureReserves(_)
        | EndSponsoringFutureReserves(_)
        | RevokeSponsorship(_)
        | Clawback(_)
        | ClawbackClaimableBalance(_)
        | SetTrustLineFlags(_)
        | LiquidityPoolDeposit(_)
        | LiquidityPoolWithdraw(_)
        | InvokeHostFunction(_)
        | ExtendFootprintTtl(_)
        | RestoreFootprint(_) => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made_up::*;
    use stellar_xdr::{PathPaymentStrictReceiveResultSuccess, PathPaymentStrictSendResultSuccess};

    const LEDGER: u32 = 9;

    /// The offer that sold 20 XLM for 5 USD.
    fn a_trade() -> ClaimAtom {
        offer((20, XLM), (5, usd(1)))
    }

    /// The trades of XLM in the first issuer's USD.
    fn read(transactions: Vec<TransactionResultResult>) -> Result<Vec<Trade>, Error> {
        let (base, quote) = (asset_id(&XLM), asset_id(&usd(1)));
        trades_in(LEDGER, &encode(transactions), &base, &quote)
    }

    /// Only the amounts of `base` and `quote`, and whether `base` was sold.
    fn amounts(claims: Vec<ClaimAtom>) -> Result<Vec<(u64, u64, bool)>, Error> {
        let trades = read(vec![succeeded(vec![sell(claims)])])?;
        let amounts = |trade: &Trade| (trade.base_amount, trade.quote_amount, trade.base_sold);
        Ok(trades.iter().map(amounts).collect())
    }

    #[test]
    fn reads_offers_and_pools_in_both_directions() {
        let claims = vec![
            offer((20, XLM), (5, usd(1))),
            offer((6, usd(1)), (21, XLM)),
            pool((22, XLM), (7, usd(1))),
            pool((8, usd(1)), (23, XLM)),
        ];
        let expected = vec![(20, 5, true), (21, 6, false), (22, 7, true), (23, 8, false)];
        assert_eq!(amounts(claims), Ok(expected));
    }

    #[test]
    fn follows_the_pair_when_it_is_turned_around() {
        let results = encode(vec![succeeded(vec![sell(vec![a_trade()])])]);
        let (base, quote) = (asset_id(&usd(1)), asset_id(&XLM));
        let trades = trades_in(LEDGER, &results, &base, &quote).unwrap();
        assert_eq!((trades[0].base_amount, trades[0].quote_amount), (5, 20));
        assert!(!trades[0].base_sold);
    }

    #[test]
    fn reads_all_five_operations_that_trade() {
        let claims = || vec![a_trade()].try_into().unwrap();
        let operations = [
            OperationResultTr::ManageSellOffer(ManageSellOfferResult::Success(matched(vec![
                a_trade(),
            ]))),
            OperationResultTr::CreatePassiveSellOffer(ManageSellOfferResult::Success(matched(
                vec![a_trade()],
            ))),
            OperationResultTr::ManageBuyOffer(ManageBuyOfferResult::Success(matched(vec![
                a_trade(),
            ]))),
            OperationResultTr::PathPaymentStrictReceive(PathPaymentStrictReceiveResult::Success(
                PathPaymentStrictReceiveResultSuccess {
                    offers: claims(),
                    last: Default::default(),
                },
            )),
            OperationResultTr::PathPaymentStrictSend(PathPaymentStrictSendResult::Success(
                PathPaymentStrictSendResultSuccess {
                    offers: claims(),
                    last: Default::default(),
                },
            )),
        ];
        for operation in operations {
            let name = operation.name();
            let trades = read(vec![succeeded(vec![OperationResult::OpInner(operation)])]);
            assert_eq!(trades.unwrap().len(), 1, "{name}");
        }
    }

    #[test]
    fn says_where_in_the_ledger_a_trade_is() {
        // Everything counts for the numbers, also what is no trade of this pair.
        let nothing = offer((0, XLM), (0, usd(1)));
        let other = offer((1, XLM), (1, usd(2)));
        let trades = read(vec![
            succeeded(vec![payment()]),
            TransactionResultResult::TxBadSeq,
            succeeded(vec![
                payment(),
                sell(vec![a_trade()]),
                sell(vec![nothing, other, a_trade(), a_trade()]),
            ]),
        ])
        .unwrap();
        let places: Vec<_> = trades
            .iter()
            .map(|trade| (trade.transaction, trade.operation, trade.fill))
            .collect();
        assert_eq!(places, [(3, 2, 0), (3, 3, 2), (3, 3, 3)]);
    }

    #[test]
    fn leaves_out_other_assets() {
        // Another issuer's USD is another asset.
        let claims = vec![
            offer((1, XLM), (1, usd(2))),
            pool((1, usd(2)), (1, XLM)),
            offer((1, usd(1)), (1, usd(2))),
        ];
        assert_eq!(amounts(claims), Ok(vec![]));
    }

    #[test]
    fn leaves_out_failed_transactions() {
        let operations = || vec![sell(vec![a_trade()])];
        let inner = InnerTransactionResultResult::TxFailed(operations().try_into().unwrap());
        let results = [
            failed(operations()),
            fee_bump(false, inner),
            // Stellar should never write this one. Only the outside says what took effect.
            fee_bump(
                false,
                InnerTransactionResultResult::TxSuccess(operations().try_into().unwrap()),
            ),
            fee_bump(false, InnerTransactionResultResult::TxBadSeq),
            TransactionResultResult::TxInsufficientBalance,
        ];
        for result in results {
            assert_eq!(read(vec![result.clone()]), Ok(vec![]), "{}", result.name());
        }
    }

    #[test]
    fn leaves_out_failed_operations() {
        let failed = [
            failed_sell(),
            OperationResult::OpInner(OperationResultTr::PathPaymentStrictSend(
                PathPaymentStrictSendResult::UnderDestmin,
            )),
            OperationResult::OpNotSupported,
        ];
        assert_eq!(read(vec![succeeded(failed.to_vec())]), Ok(vec![]));
    }

    #[test]
    fn counts_a_trade_with_a_fee_bump_once() {
        let operations = vec![sell(vec![a_trade()])].try_into().unwrap();
        let bumped = fee_bump(true, InnerTransactionResultResult::TxSuccess(operations));
        assert_eq!(read(vec![bumped]).unwrap().len(), 1);
    }

    #[test]
    fn refuses_a_fee_bump_that_contradicts_itself() {
        let operations = vec![sell(vec![a_trade()])].try_into().unwrap();
        let contradiction = fee_bump(true, InnerTransactionResultResult::TxFailed(operations));
        assert_eq!(read(vec![contradiction]), Err(Error::Malformed(LEDGER)));
    }

    #[test]
    fn leaves_out_fills_without_a_price() {
        let claims = vec![
            // Stellar deletes an offer that nobody can use any more, and lists it like this.
            offer((0, XLM), (0, usd(1))),
            // The last bit of a path payment can be too small to buy anything.
            offer((0, XLM), (3, usd(1))),
            offer((0, usd(1)), (3, XLM)),
            // Nor the other way round, though Stellar never lets a buyer pay nothing.
            offer((3, XLM), (0, usd(1))),
            offer((3, usd(1)), (0, XLM)),
            // The smallest trade there is.
            offer((1, XLM), (1, usd(1))),
        ];
        assert_eq!(amounts(claims), Ok(vec![(1, 1, true)]));
    }

    #[test]
    fn refuses_amounts_below_zero() {
        for (sold, bought) in [(-1, 1), (1, -1), (-1, 0), (i64::MIN, i64::MIN)] {
            for fill in [offer, pool] {
                let claims = vec![fill((sold, XLM), (bought, usd(1)))];
                assert_eq!(amounts(claims), Err(Error::NegativeAmount(LEDGER)));
            }
        }
    }

    #[test]
    fn refuses_fills_in_the_old_form() {
        // Also one of other assets: with it, the results are not from protocol 30.
        for asset in [usd(1), usd(2)] {
            let old = old_offer((1, XLM), (1, asset));
            assert_eq!(amounts(vec![old]), Err(Error::OldFill(LEDGER)));
        }
    }

    #[test]
    fn refuses_results_that_are_cut_short_or_have_bytes_left_over() {
        let results = encode(vec![succeeded(vec![sell(vec![a_trade()])])]);
        let (base, quote) = (asset_id(&XLM), asset_id(&usd(1)));
        let malformed = Err(Error::Malformed(LEDGER));
        for length in 0..results.len() {
            let cut = trades_in(LEDGER, &results[..length], &base, &quote);
            assert_eq!(cut, malformed, "{length} bytes");
        }
        let longer = [&results[..], &[0; 4]].concat();
        assert_eq!(trades_in(LEDGER, &longer, &base, &quote), malformed);
    }
}
