//! Shows what a journal of the price guest says.

use price_journal::{AssetId, PriceJournal};
use stellar_strkey::ed25519::PublicKey;

/// A Stellar network, and the validators this project trusts there. `docs/trust-model.md` says
/// where the list comes from. Both values are hashes, in hex.
struct Network {
    name: &'static str,
    id: &'static str,
    quorum_set_hash: &'static str,
}

const NETWORKS: [Network; 2] = [
    Network {
        name: "testnet",
        id: "cee0302d59844d32bdca915c8203dd44b33fbb7edc19051ea37abedf28ecd472",
        quorum_set_hash: "59d361aef699a1ca165dfcea7ebdedf8f9889c35cf76b35cfcb173cd72a2d669",
    },
    Network {
        name: "mainnet",
        id: "7ac33997544e3175d266bd022439b22cdb16508c01163f26e5cb2a3e1045a979",
        quorum_set_hash: "040355b75766e6799d1ef69ce03f114530a06d922dd64b5e885da907a453841d",
    },
];

/// The name of the journal's network, if this project trusts the validators who signed. Anyone
/// can invent validators and have them sign ledgers that never existed, so a proof about others
/// says nothing about Stellar.
pub fn trusted_network(journal: &PriceJournal) -> Option<&'static str> {
    let trusted = NETWORKS.iter().find(|network| {
        network.id == hex::encode(journal.network_id)
            && network.quorum_set_hash == hex::encode(journal.quorum_set_hash)
    })?;
    Some(trusted.name)
}

pub fn print(network: &str, journal: &PriceJournal) {
    let price = |price| decimal(price, PriceJournal::DECIMALS);
    println!("network       Stellar {network}, signed by the validators in quorum-sets/");
    println!(
        "ledgers       {} to {}, the last with hash {}",
        journal.start_ledger,
        journal.end_ledger,
        hex::encode(journal.checkpoint_id)
    );
    println!("price of      {}", asset(&journal.base));
    println!("in            {}", asset(&journal.quote));
    println!("TWAP          {}", price(journal.twap));
    println!("VWAP          {}", price(journal.vwap));
    println!(
        "from          {} ms to {} ms since 1970; the last trade can be as old as the first",
        journal.twap_start_ms, journal.twap_end_ms
    );
    println!(
        "trades        {}: {} for {}",
        journal.trade_count,
        decimal(journal.base_volume, 7),
        decimal(journal.quote_volume, 7)
    );
}

/// XLM, or a code and its issuer. The guest accepts no other bytes.
fn asset(id: &AssetId) -> String {
    if *id == [0; 48] {
        return "XLM".into();
    }
    let code: String = id[4..16]
        .iter()
        .take_while(|byte| **byte != 0)
        .map(|byte| char::from(*byte))
        .collect();
    let mut issuer = [0; 32];
    issuer.copy_from_slice(&id[16..]);
    format!("{code}:{}", PublicKey(issuer))
}

/// A whole number of the smallest unit, written with this many decimals.
fn decimal(number: u128, decimals: u32) -> String {
    let one = 10u128.pow(decimals);
    let width = decimals as usize;
    format!("{}.{:0width$}", number / one, number % one)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn journal(network: &str) -> PriceJournal {
        let path = format!(
            "{}/../test-data/{network}/prices.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let file = std::fs::read_to_string(path).unwrap();
        let file: serde_json::Value = serde_json::from_str(&file).unwrap();
        let bytes = hex::decode(file["journal"].as_str().unwrap()).unwrap();
        PriceJournal::decode(&bytes).unwrap()
    }

    #[test]
    fn trusts_only_the_approved_validators_of_each_network() {
        let (testnet, mainnet) = (journal("testnet"), journal("pubnet"));
        assert_eq!(trusted_network(&testnet), Some("testnet"));
        assert_eq!(trusted_network(&mainnet), Some("mainnet"));

        let mut others = mainnet;
        others.quorum_set_hash[31] ^= 1;
        assert_eq!(trusted_network(&others), None);
        // Testnet's validators say nothing about mainnet.
        let mixed = PriceJournal {
            quorum_set_hash: testnet.quorum_set_hash,
            ..mainnet
        };
        assert_eq!(trusted_network(&mixed), None);
    }

    #[test]
    fn writes_assets_and_prices_as_stellar_does() {
        let mainnet = journal("pubnet");
        assert_eq!(asset(&mainnet.base), "XLM");
        assert_eq!(
            asset(&mainnet.quote),
            "USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN"
        );
        assert_eq!(decimal(mainnet.twap, 14), "0.11463520069854");
        assert_eq!(decimal(5, 7), "0.0000005");
        assert_eq!(decimal(12_000_000, 7), "1.2000000");
    }
}
