//! Results of transactions that never happened.

use stellar_xdr::{
    AccountId, AlphaNum4, Asset, AssetCode4, ClaimAtom, ClaimLiquidityAtom, ClaimOfferAtom,
    ClaimOfferAtomV0, Hash, InnerTransactionResult, InnerTransactionResultPair,
    InnerTransactionResultResult, Limits, ManageOfferSuccessResult, ManageOfferSuccessResultOffer,
    ManageSellOfferResult, OperationResult, OperationResultTr, PaymentResult, PublicKey,
    TransactionResult, TransactionResultPair, TransactionResultResult, TransactionResultSet,
    Uint256, WriteXdr,
};

pub const XLM: Asset = Asset::Native;

/// One of many assets called "USD".
pub fn usd(issuer: u8) -> Asset {
    Asset::CreditAlphanum4(AlphaNum4 {
        asset_code: AssetCode4(*b"USD\0"),
        issuer: AccountId(PublicKey::PublicKeyTypeEd25519(Uint256([issuer; 32]))),
    })
}

/// An offer that gave some of the first asset for some of the second.
pub fn offer(sold: (i64, Asset), bought: (i64, Asset)) -> ClaimAtom {
    ClaimAtom::OrderBook(ClaimOfferAtom {
        amount_sold: sold.0,
        asset_sold: sold.1,
        amount_bought: bought.0,
        asset_bought: bought.1,
        ..Default::default()
    })
}

/// The same, from a liquidity pool.
pub fn pool(sold: (i64, Asset), bought: (i64, Asset)) -> ClaimAtom {
    ClaimAtom::LiquidityPool(ClaimLiquidityAtom {
        amount_sold: sold.0,
        asset_sold: sold.1,
        amount_bought: bought.0,
        asset_bought: bought.1,
        ..Default::default()
    })
}

/// The same, as Stellar wrote it before protocol 18.
pub fn old_offer(sold: (i64, Asset), bought: (i64, Asset)) -> ClaimAtom {
    ClaimAtom::V0(ClaimOfferAtomV0 {
        amount_sold: sold.0,
        asset_sold: sold.1,
        amount_bought: bought.0,
        asset_bought: bought.1,
        ..Default::default()
    })
}

/// An operation that offered something for sale, and was matched with these.
pub fn sell(claims: Vec<ClaimAtom>) -> OperationResult {
    let success = ManageSellOfferResult::Success(matched(claims));
    OperationResult::OpInner(OperationResultTr::ManageSellOffer(success))
}

pub fn matched(claims: Vec<ClaimAtom>) -> ManageOfferSuccessResult {
    ManageOfferSuccessResult {
        offers_claimed: claims.try_into().unwrap(),
        offer: ManageOfferSuccessResultOffer::Deleted,
    }
}

/// An offer that its owner could not pay for.
pub fn failed_sell() -> OperationResult {
    let failure = ManageSellOfferResult::Underfunded;
    OperationResult::OpInner(OperationResultTr::ManageSellOffer(failure))
}

pub fn payment() -> OperationResult {
    OperationResult::OpInner(OperationResultTr::Payment(PaymentResult::Success))
}

pub fn succeeded(operations: Vec<OperationResult>) -> TransactionResultResult {
    TransactionResultResult::TxSuccess(operations.try_into().unwrap())
}

pub fn failed(operations: Vec<OperationResult>) -> TransactionResultResult {
    TransactionResultResult::TxFailed(operations.try_into().unwrap())
}

/// A transaction that succeeded, or failed, after somebody else paid the fee for it.
pub fn fee_bump(succeeded: bool, inner: InnerTransactionResultResult) -> TransactionResultResult {
    let inner = InnerTransactionResultPair {
        transaction_hash: Hash([2; 32]),
        result: InnerTransactionResult {
            result: inner,
            ..Default::default()
        },
    };
    match succeeded {
        true => TransactionResultResult::TxFeeBumpInnerSuccess(inner),
        false => TransactionResultResult::TxFeeBumpInnerFailed(inner),
    }
}

/// The XDR of a ledger's results.
pub fn encode(transactions: Vec<TransactionResultResult>) -> Vec<u8> {
    let pair = |result| TransactionResultPair {
        transaction_hash: Hash([1; 32]),
        result: TransactionResult {
            result,
            ..Default::default()
        },
    };
    let results: Vec<_> = transactions.into_iter().map(pair).collect();
    let set = TransactionResultSet {
        results: results.try_into().unwrap(),
    };
    set.to_xdr(Limits::none()).unwrap()
}
