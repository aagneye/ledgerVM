# A proof of a mainnet price

Made on 29 December 2026 on one Tesla T4 in 32 minutes, from ledgers 66246071 to 66246270 of Stellar's mainnet. It says what one XLM was worth in Circle's USDC, on average over 15 minutes and 25 seconds:

| | |
|---|---|
| By time (TWAP) | 0.11193278704452 |
| By volume (VWAP) | 0.11194669996176 |
| Trades | 69, with 1,262.5657134 XLM |

To check it on your own computer, run this in the folder of the repository. It copies the proof out of this page and checks it:

```bash
sed -n '/^```json$/,/^```$/p' proofs/milestone-10/README.md | sed '1d;$d' > mainnet-proof.json
cargo run --release --locked -p ledgervm -- verify mainnet-proof.json
```

The first line of the answer is `VALID`. Change one digit of `seal` or `journal` in the file, and it is refused.

The proof is printed here because no file but documents may change since the [freeze](../../reports/milestone-11.md#2-the-freeze). The file lists all four cards of the server, and this proof used one of them. The other runs are in [Milestone 10](../../reports/milestone-10.md#with-graphics-cards).

```json
{
  "schema_version": 1,
  "image_id": "e70c5bca23e571e18a138f2b9c3b50d21af462ec499782ccf82d8e41263d0ddc",
  "seal": "2f34b762161b8da7a86b07c743a0cad0483956d3be8d6c714a6c6324a202ae88e6dd87872a20c197eaac5e4f6dc0688108558917f23be52b102113d6d495031146636ec813670073de5f64cc54471795ad75ba3802fd49c6b94f2ffbb6d8f5c6736fcb1a1056c8279558fce774493044de504394cf94fb14c3bd676eaa0e195878439e821a200a1a30a83a84fa4866430c3e1f7e904db62c1bffc4e2376580756e00b0dd0b8627b81022a56c568de3a454580f2b4a79e5282da9ec0e8cb977a22a06e2082e3642b24290ac331205da656d129543896707cad2a454e57c4e52cf3724541a0e89ae3211a3f276339cac3abf800370ae38013d49a928e550e1a5a19d281dc0",
  "selector": "2f34b762",
  "journal": "000000027ac33997544e3175d266bd022439b22cdb16508c01163f26e5cb2a3e1045a979040355b75766e6799d1ef69ce03f114530a06d922dd64b5e885da907a453841d5f93f6da065dfc53828a8c2625cfb574ed10c632b056073b6fc775abb3c5264603f2d5b703f2d67e000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000015553444300000000000000003b9911380efe988ba0a8900eb1cfe44f366f7dbe946bed077240f7f624df15c5000001a2c0429c4d000001a2c050b9bc00000045000000000000000000000002f08c3d2e000000000000000000000000543ec84b000000000000000000000a2e2366ab44000000000000000000000a2e765418900000000e",
  "journal_digest": "9cee97a4bea7ad04fa3dbbaf869f8668c8d08c550188ef312c47b0f6eae2d77b",
  "guest_build_hash": "200351bc54dd886b03a5db0485651f124c2016a5dbab3b40241131eeb5ec4f18",
  "risc0_version": "3.2.0",
  "trusted_setup_id": "11c855c06d28f81bac2bda31c347fe8e64d1049ca608630fcfd87f608160570c",
  "network_id": "7ac33997544e3175d266bd022439b22cdb16508c01163f26e5cb2a3e1045a979",
  "input_manifest_hash": "77459c9d77948327f9d2d0603c7c782e8ee8717cba37e5701a1f77434778cf32",
  "proving_metadata": {
    "finished_at": 1798525081,
    "seconds": 1919,
    "segments": 383,
    "total_cycles": 400818176,
    "user_cycles": 316325169,
    "segment_limit_po2": 20,
    "gpus": [
      "Tesla T4",
      "Tesla T4",
      "Tesla T4",
      "Tesla T4"
    ],
    "peak_gpu_memory_mib": 10175,
    "cpu": "AMD EPYC 7V12 64-Core Processor",
    "cpu_threads": 64,
    "memory_mib": 443385,
    "peak_memory_mib": 11098,
    "wrap_seconds": 8
  }
}
```
