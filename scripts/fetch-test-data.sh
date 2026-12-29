#!/usr/bin/env bash
# Repeats how the ledgers in test-data/ were made: downloads the original files from
# SDF's history archives, checks their SHA-256, cuts the same ledgers out of them and
# compares the result with test-data/. Needs curl, gunzip and Rust; downloads 8 MB.
# `fetch-test-data.sh <folder>` also leaves the new slices in that folder.
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
out=${1:-$work/cut}
mkdir -p "$out"
out=$(cd "$out" && pwd)
cd "$(dirname "$0")/.."

sha256() { if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }

# slice <folder> <archive> <checkpoint> <first ledger> <last ledger>
slice() {
  local name=$1 archive=$2 checkpoint=$3 first=$4 last=$5
  local path=${checkpoint:0:2}/${checkpoint:2:2}/${checkpoint:4:2}
  mkdir -p "$out/$name"
  for kind in ledger results transactions scp; do
    local file=$kind-$checkpoint.xdr
    curl -sS --fail --retry 3 -o "$work/$file.gz" "$archive/$kind/$path/$file.gz"
    (cd "$work" && grep " $file.gz\$" "$repo/test-data/SOURCES.sha256" | sha256 -c -)
    gunzip "$work/$file.gz"
    # What validators signed about a ledger vouches for the one before it, so the last
    # two files are cut one ledger later.
    local from=$first to=$last
    case $kind in transactions | scp) from=$((last + 1)) to=$((last + 1)) ;; esac
    cargo run --locked -q -p stellar-archive --example cut -- \
      "$kind" "$from" "$to" "$work/$file" "$out/$name/$kind.xdr"
  done
}

repo=$PWD
slice testnet https://history.stellar.org/prd/core-testnet/core_testnet_001 0062c7bf 6473657 6473660
slice testnet-6497651-6497662 https://history.stellar.org/prd/core-testnet/core_testnet_001 0063257f 6497651 6497662
slice pubnet https://history.stellar.org/prd/core-live/core_live_001 03f2703f 66220070 66220073

(cd "$out" && sha256 -c "$repo/test-data/SHA256SUMS")
echo "test-data/ matches the archives."
