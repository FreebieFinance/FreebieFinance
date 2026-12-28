#!/bin/bash
# Builds the program in the only format Solana still accepts for new deployments (SBPF v3).
# The default of the Solana 3.x tools passes every local test and is refused on mainnet.
cargo build-sbf --arch v3 --tools-version v1.57 "$@"
