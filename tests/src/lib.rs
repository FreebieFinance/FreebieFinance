//! Test harness: the compiled program in a simulated Solana.

use std::{path::PathBuf, str::FromStr};

use base64::{prelude::BASE64_STANDARD, Engine};
use litesvm::LiteSVM;
use sha2::{Digest, Sha256};
use solana_account::Account;
use solana_clock::Clock;
use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::Keypair;
use solana_message::{v0, VersionedMessage};
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

pub const TOKEN: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
pub const SYSTEM: &str = "11111111111111111111111111111111";
pub const LOADER: &str = "BPFLoaderUpgradeab1e11111111111111111111111";
pub const PYTH: &str = "rec2HHDDnjLfj4kE7VyEtFA1HPGQLK33259532cRyHp";
pub const FEEDS: [&str; 3] = [
    "e62df6c8b4a85fe1a67db44dc12de5db330f7ac66b72dc658afedf0f4a415b43",
    "ff61491a931112ddf1bd8147cd1b641375f79f5825126d665480874634fd0ace",
    "ef0d8b6fda2ceba41da15d4095d1da392a0d2f8ed0c6c7bc0f4cfac8c280b56d",
];
pub const USD: u64 = 1_000_000;
pub const START: i64 = 1_798_500_000;
pub const WINDOW: i64 = 3_600;

pub type Outcome = Result<(), String>;

pub fn pk(s: &str) -> Pubkey {
    Pubkey::from_str(s).unwrap()
}
pub fn w(k: Pubkey) -> AccountMeta {
    AccountMeta::new(k, false)
}
pub fn r(k: Pubkey) -> AccountMeta {
    AccountMeta::new_readonly(k, false)
}
pub fn sig(k: Pubkey) -> AccountMeta {
    AccountMeta::new(k, true)
}
pub fn u64_at(d: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(d[at..at + 8].try_into().unwrap())
}
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}
fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// Everything about a price account that the program looks at.
#[derive(Clone)]
pub struct Price {
    pub asset: usize,
    pub price: i64,
    pub exponent: i32,
    pub time: i64,
    pub prev: i64,
    pub full: bool,
    pub owner: Pubkey,
}

impl Price {
    /// The first price at or after `time`, in whole dollars.
    pub fn first(asset: usize, dollars: f64, time: i64) -> Self {
        let price = (dollars * 1e8) as i64;
        Self { asset, price, exponent: -8, time, prev: time - 1, full: true, owner: pk(PYTH) }
    }
}

pub struct User {
    pub key: Keypair,
    pub usdc: Pubkey,
}

pub struct World {
    pub svm: LiteSVM,
    pub program: Pubkey,
    pub admin: Keypair,
    pub operator: Keypair,
    pub usdc: Pubkey,
    pub config: Pubkey,
    pub orders: Pubkey,
    pub prizes: Pubkey,
    pub settlement: Pubkey,
}

impl World {
    /// Set up with a $175 order limit, $50 per trade, $500 a day, and $1,000 of prize money.
    pub fn new() -> Self {
        let mut w = Self::bare();
        let admin = w.admin.insecure_clone();
        let ix = w.initialize_ix(&admin.pubkey());
        w.send(ix, &[&admin]).expect("initialize");
        w.set_token(w.prizes, w.usdc, w.config, 1_000 * USD);
        w
    }

    pub fn bare() -> Self {
        let source = include_str!("../../programs/freebie/src/lib.rs");
        let program = pk(source.split("declare_id!(\"").nth(1).unwrap().split('"').next().unwrap());
        // PROGRAM_SO lets scripts/mutants.sh point the same tests at a deliberately broken build
        let so = std::env::var("PROGRAM_SO")
            .map_or(root().join("target/deploy/freebie.so"), PathBuf::from);
        let mut svm = LiteSVM::new();
        svm.add_program_from_file(program, so).expect("run scripts/build.sh first");
        let pda = |seed: &[u8]| Pubkey::find_program_address(&[seed], &program).0;
        let mut w = Self {
            config: pda(b"config"),
            orders: pda(b"orders"),
            prizes: pda(b"prizes"),
            settlement: Pubkey::new_unique(),
            usdc: pk("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"),
            admin: Keypair::new(),
            operator: Keypair::new(),
            program,
            svm,
        };
        for k in [w.admin.pubkey(), w.operator.pubkey()] {
            w.svm.airdrop(&k, 1_000_000_000_000).unwrap();
        }
        w.warp_to(START);
        let mut mint = vec![0; 82];
        mint[44] = 6;
        mint[45] = 1;
        w.set(w.usdc, pk(TOKEN), mint);
        w.set_token(w.settlement, w.usdc, w.admin.pubkey(), 0);
        // our upgrade authority, as the real loader stores it
        let key = Pubkey::find_program_address(&[program.as_ref()], &pk(LOADER)).0;
        let mut a = w.svm.get_account(&key).unwrap_or_default();
        a.data.resize(a.data.len().max(45), 0);
        a.data[0..4].copy_from_slice(&3u32.to_le_bytes());
        a.data[12] = 1;
        a.data[13..45].copy_from_slice(w.admin.pubkey().as_ref());
        a.owner = pk(LOADER);
        a.lamports = 100_000_000_000;
        w.svm.set_account(key, a).unwrap();
        w
    }

    fn set(&mut self, key: Pubkey, owner: Pubkey, data: Vec<u8>) {
        let a = Account { lamports: 100_000_000, data, owner, ..Default::default() };
        self.svm.set_account(key, a).unwrap();
    }

    pub fn set_token(&mut self, key: Pubkey, mint: Pubkey, owner: Pubkey, amount: u64) {
        let mut data = vec![0; 165];
        data[0..32].copy_from_slice(mint.as_ref());
        data[32..64].copy_from_slice(owner.as_ref());
        data[64..72].copy_from_slice(&amount.to_le_bytes());
        data[108] = 1;
        self.set(key, pk(TOKEN), data);
    }

    pub fn balance(&self, key: Pubkey) -> u64 {
        u64_at(&self.data(key), 64)
    }

    pub fn data(&self, key: Pubkey) -> Vec<u8> {
        self.svm.get_account(&key).unwrap().data
    }

    pub fn now(&self) -> i64 {
        self.svm.get_sysvar::<Clock>().unix_timestamp
    }

    pub fn warp_to(&mut self, time: i64) {
        let mut clock: Clock = self.svm.get_sysvar();
        clock.unix_timestamp = time;
        self.svm.set_sysvar(&clock);
    }

    pub fn user(&mut self, usdc: u64) -> User {
        let key = Keypair::new();
        self.svm.airdrop(&key.pubkey(), 10_000_000_000).unwrap();
        let account = Pubkey::new_unique();
        self.set_token(account, self.usdc, key.pubkey(), usdc);
        User { key, usdc: account }
    }

    /// Runs one instruction. An error is the program's error name.
    pub fn send(&mut self, ix: Instruction, signers: &[&Keypair]) -> Outcome {
        self.svm.expire_blockhash();
        let hash = self.svm.latest_blockhash();
        let message = v0::Message::try_compile(&signers[0].pubkey(), &[ix], &[], hash).unwrap();
        let tx = VersionedTransaction::try_new(VersionedMessage::V0(message), signers).unwrap();
        self.svm.send_transaction(tx).map(|_| ()).map_err(|e| {
            let logs = e.meta.logs.join("\n");
            logs.split("Error Code: ")
                .nth(1)
                .and_then(|s| s.split('.').next())
                .map_or_else(|| format!("{:?}\n{logs}", e.err), str::to_owned)
        })
    }

    pub fn ix(&self, name: &str, args: &[&[u8]], accounts: Vec<AccountMeta>) -> Instruction {
        let mut data = Sha256::digest(format!("global:{name}"))[..8].to_vec();
        data.extend(args.concat());
        Instruction { program_id: self.program, data, accounts }
    }

    pub fn initialize_ix(&self, admin: &Pubkey) -> Instruction {
        let loader = Pubkey::find_program_address(&[self.program.as_ref()], &pk(LOADER)).0;
        self.ix(
            "initialize",
            &[
                self.operator.pubkey().as_ref(),
                &(175 * USD).to_le_bytes(),
                &(50 * USD).to_le_bytes(),
                &(500 * USD).to_le_bytes(),
                &rule(WINDOW, 50, 0),
            ],
            vec![
                sig(*admin),
                w(self.config),
                r(self.usdc),
                w(self.orders),
                w(self.prizes),
                r(self.settlement),
                r(loader),
                r(pk(TOKEN)),
                r(pk(SYSTEM)),
            ],
        )
    }

    // Orders

    pub fn order(&self, payer: &Pubkey, id: [u8; 16]) -> Pubkey {
        Pubkey::find_program_address(&[b"order", payer.as_ref(), &id], &self.program).0
    }

    pub fn pay_order(&mut self, u: &User, id: [u8; 16], amount: u64) -> Outcome {
        let payer = u.key.pubkey();
        let accounts = vec![
            sig(payer),
            r(self.config),
            w(self.order(&payer, id)),
            w(u.usdc),
            w(self.orders),
            r(pk(TOKEN)),
            r(pk(SYSTEM)),
        ];
        self.send(self.ix("pay_order", &[&id, &amount.to_le_bytes()], accounts), &[&u.key])
    }

    pub fn deliver(&mut self, order: Pubkey, to: Pubkey, signer: &Keypair) -> Outcome {
        let accounts = vec![
            sig(signer.pubkey()),
            r(self.config),
            w(order),
            w(self.orders),
            w(to),
            r(pk(TOKEN)),
        ];
        self.send(self.ix("deliver_order", &[], accounts), &[signer])
    }

    /// `name` is refund_order or reclaim_order.
    pub fn give_back(
        &mut self,
        name: &str,
        order: Pubkey,
        to: Pubkey,
        signer: &Keypair,
    ) -> Outcome {
        let accounts = vec![
            sig(signer.pubkey()),
            r(self.config),
            w(order),
            w(self.orders),
            w(to),
            r(pk(TOKEN)),
        ];
        self.send(self.ix(name, &[], accounts), &[signer])
    }

    // Trades

    pub fn trade(&self, id: [u8; 16]) -> Pubkey {
        Pubkey::find_program_address(&[b"trade", &id], &self.program).0
    }

    pub fn open(&mut self, id: [u8; 16], hash: [u8; 32], asset: u8, up: bool, max: u64) -> Outcome {
        let key = self.operator.insecure_clone();
        self.open_as(&key, id, hash, asset, up, max)
    }

    pub fn open_as(
        &mut self,
        signer: &Keypair,
        id: [u8; 16],
        hash: [u8; 32],
        asset: u8,
        up: bool,
        max: u64,
    ) -> Outcome {
        let accounts = vec![
            sig(signer.pubkey()),
            w(self.config),
            w(self.trade(id)),
            r(self.prizes),
            r(pk(SYSTEM)),
        ];
        let args: [&[u8]; 5] = [&id, &hash, &[asset], &[u8::from(up)], &max.to_le_bytes()];
        self.send(self.ix("open_trade", &args, accounts), &[signer])
    }

    pub fn put_price(&mut self, p: &Price) -> Pubkey {
        let mut d = vec![34, 241, 35, 99, 157, 126, 244, 205];
        d.extend([7; 32]);
        d.extend(if p.full { vec![1] } else { vec![0, 5] });
        d.extend(hex(FEEDS[p.asset]));
        d.extend(p.price.to_le_bytes());
        d.extend(1_000u64.to_le_bytes());
        d.extend(p.exponent.to_le_bytes());
        d.extend(p.time.to_le_bytes());
        d.extend(p.prev.to_le_bytes());
        d.extend([0; 24]);
        d.resize(134, 0);
        let key = Pubkey::new_unique();
        self.set(key, p.owner, d);
        key
    }

    /// `name` is record_entry or settle_trade. Signed by a stranger: anyone may bring a price.
    pub fn read_price(&mut self, name: &str, id: [u8; 16], p: &Price) -> Outcome {
        let price = self.put_price(p);
        self.read_price_account(name, id, price)
    }

    pub fn read_price_account(&mut self, name: &str, id: [u8; 16], price: Pubkey) -> Outcome {
        let stranger = Keypair::new();
        self.svm.airdrop(&stranger.pubkey(), 1_000_000_000).unwrap();
        let accounts = vec![w(self.config), w(self.trade(id)), r(price)];
        self.send(self.ix(name, &[], accounts), &[&stranger])
    }

    pub fn pay_win(&mut self, id: [u8; 16], to: Pubkey, salt: [u8; 32], amount: u64) -> Outcome {
        let key = self.operator.insecure_clone();
        self.pay_win_as(&key, id, to, salt, amount)
    }

    pub fn pay_win_as(
        &mut self,
        signer: &Keypair,
        id: [u8; 16],
        to: Pubkey,
        salt: [u8; 32],
        amount: u64,
    ) -> Outcome {
        let accounts = vec![
            sig(signer.pubkey()),
            w(self.config),
            w(self.trade(id)),
            w(self.prizes),
            w(to),
            r(pk(TOKEN)),
        ];
        self.send(self.ix("pay_win", &[&salt, &amount.to_le_bytes()], accounts), &[signer])
    }

    pub fn void_as(&mut self, signer: &Keypair, id: [u8; 16]) -> Outcome {
        let accounts = vec![sig(signer.pubkey()), w(self.config), w(self.trade(id))];
        self.send(self.ix("void_trade", &[&[3]], accounts), &[signer])
    }

    pub fn void(&mut self, id: [u8; 16]) -> Outcome {
        let key = self.operator.insecure_clone();
        self.void_as(&key, id)
    }

    // Admin

    pub fn admin_ix(&mut self, signer: &Keypair, name: &str, args: &[&[u8]]) -> Outcome {
        let accounts = vec![sig(signer.pubkey()), w(self.config)];
        self.send(self.ix(name, args, accounts), &[signer])
    }

    pub fn admin(&mut self, name: &str, args: &[&[u8]]) -> Outcome {
        let key = self.admin.insecure_clone();
        self.admin_ix(&key, name, args)
    }

    pub fn propose_settlement(&mut self, signer: &Keypair, to: Pubkey) -> Outcome {
        let accounts = vec![sig(signer.pubkey()), w(self.config), r(to)];
        self.send(self.ix("propose_settlement", &[], accounts), &[signer])
    }

    pub fn withdraw_prizes(&mut self, signer: &Keypair, to: Pubkey, amount: u64) -> Outcome {
        let accounts =
            vec![sig(signer.pubkey()), r(self.config), w(self.prizes), w(to), r(pk(TOKEN))];
        self.send(self.ix("withdraw_prizes", &[&amount.to_le_bytes()], accounts), &[signer])
    }

    pub fn set_aside(&self) -> u64 {
        u64_at(&self.data(self.config), 8 + 32 * 5 + 8 + 32 + 8 * 5)
    }

    /// 0 open, 1 won, 2 lost, 3 paid, 4 void
    pub fn trade_status(&self, id: [u8; 16]) -> u8 {
        self.data(self.trade(id))[8 + 16 + 32 + 1 + 1 + 8 + 22 + 48]
    }

    /// Entry and exit price, in units of 10^-8 dollars.
    pub fn trade_prices(&self, id: [u8; 16]) -> (u64, u64) {
        let d = self.data(self.trade(id));
        (u64_at(&d, 8 + 16 + 32 + 2 + 8 + 22 + 16), u64_at(&d, 8 + 16 + 32 + 2 + 8 + 22 + 32))
    }
}

pub fn rule(window: i64, bps: u16, lag: i64) -> Vec<u8> {
    [&window.to_le_bytes()[..], &bps.to_le_bytes(), &lag.to_le_bytes()].concat()
}

/// What the server computes for a trade's owner.
pub fn owner_hash(id: [u8; 16], wallet: &Pubkey, salt: [u8; 32]) -> [u8; 32] {
    Sha256::new().chain_update(id).chain_update(wallet).chain_update(salt).finalize().into()
}

#[derive(serde::Deserialize)]
pub struct Row {
    pub key: String,
    pub owner: String,
    pub data: String,
}
#[derive(serde::Deserialize)]
struct Snapshot {
    accounts: Vec<Row>,
}

/// Real price accounts, copied from mainnet by scripts/snapshot-prices.py: BTC, ETH, SOL.
pub fn mainnet_prices(w: &mut World) -> Vec<(Pubkey, Vec<u8>)> {
    let file = std::fs::read(root().join("fixtures/pyth.json")).unwrap();
    let snap: Snapshot = serde_json::from_slice(&file).unwrap();
    snap.accounts
        .iter()
        .map(|a| {
            let data = BASE64_STANDARD.decode(&a.data).unwrap();
            w.set(pk(&a.key), pk(&a.owner), data.clone());
            (pk(&a.key), data)
        })
        .collect()
}
