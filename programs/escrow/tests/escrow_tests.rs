use anchor_lang::{
    error::ErrorCode, prelude::Pubkey, AccountDeserialize, InstructionData, ToAccountMetas,
};
use anchor_spl::token_interface::TokenAccount;
use escrow::{
    error::EscrowError,
    state::{DealCounter, EscrowState, EscrowStatus, COUNTER_SEED, ESCROW_SEED, VAULT_SEED},
};
use litesvm::LiteSVM;
use solana_instruction_error::InstructionError;
use solana_keypair::Keypair;
use solana_message::{AccountMeta, Instruction, Message};
use solana_signer::Signer;
use solana_transaction::{Transaction, TransactionError};
use std::{fs, path::PathBuf};

const DECIMALS: u8 = 6;
const TOKEN_PROGRAM: Pubkey = anchor_spl::token_2022::ID;
const AMOUNT: u64 = 100_000;
// SPL Token `TokenError::InsufficientFunds`, returned by the token program itself.
const INSUFFICIENT_FUNDS: u32 = 1;
// System program `SystemError::AccountAlreadyInUse`.
const ACCOUNT_ALREADY_IN_USE: u32 = 0;

// ---------- setup ----------

fn program_bytes(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/deploy/{name}.so"));
    fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "Build the programs with `anchor build --ignore-keys` before running tests. Could not read {}: {error}",
            path.display()
        )
    })
}

fn to_metas(accounts: impl ToAccountMetas) -> Vec<AccountMeta> {
    accounts
        .to_account_metas(None)
        .into_iter()
        .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable })
        .collect()
}

/// `payer` only pays fees, so lamport and rent checks on `sender` stay exact.
fn send(svm: &mut LiteSVM, payer: &Keypair, signers: &[&Keypair], instruction: Instruction) -> Result<(), TransactionError> {
    // A fresh blockhash keeps a repeated identical instruction from failing as AlreadyProcessed.
    svm.expire_blockhash();
    let mut all_signers = vec![payer];
    all_signers.extend_from_slice(signers);
    let message = Message::new(&[instruction], Some(&payer.pubkey()));
    let transaction = Transaction::new(&all_signers, message, svm.latest_blockhash());
    svm.send_transaction(transaction).map(|_| ()).map_err(|failed| failed.err)
}

fn get_ata(wallet: &Pubkey, mint: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[wallet.as_ref(), TOKEN_PROGRAM.as_ref(), mint.as_ref()],
        &anchor_spl::associated_token::ID,
    )
    .0
}

fn counter_pda(sender: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[COUNTER_SEED, sender.as_ref()], &escrow::ID).0
}

fn escrow_pda(sender: &Pubkey, deal_id: u64) -> Pubkey {
    Pubkey::find_program_address(&[ESCROW_SEED, sender.as_ref(), &deal_id.to_le_bytes()], &escrow::ID).0
}

fn vault_pda(escrow_state: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[VAULT_SEED, escrow_state.as_ref()], &escrow::ID).0
}

// ---------- token helpers (via the starter program) ----------

fn create_mint(svm: &mut LiteSVM, payer: &Keypair, authority: &Keypair) -> Pubkey {
    let mint = Keypair::new();
    let accounts = solana_level_1_token_starter::accounts::CreateToken {
        payer: payer.pubkey(),
        authority: authority.pubkey(),
        mint: mint.pubkey(),
        token_program: TOKEN_PROGRAM,
        system_program: anchor_lang::system_program::ID,
    };
    let instruction = Instruction {
        program_id: solana_level_1_token_starter::ID,
        accounts: to_metas(accounts),
        data: solana_level_1_token_starter::instruction::CreateToken { decimals: DECIMALS }.data(),
    };
    send(svm, payer, &[authority, &mint], instruction).expect("create_token must succeed");
    mint.pubkey()
}

fn create_ata(svm: &mut LiteSVM, payer: &Keypair, owner: &Pubkey, mint: &Pubkey) -> Pubkey {
    let token_account = get_ata(owner, mint);
    let accounts = solana_level_1_token_starter::accounts::CreateTokenAccount {
        payer: payer.pubkey(),
        owner: *owner,
        mint: *mint,
        token_account,
        token_program: TOKEN_PROGRAM,
        associated_token_program: anchor_spl::associated_token::ID,
        system_program: anchor_lang::system_program::ID,
    };
    let instruction = Instruction {
        program_id: solana_level_1_token_starter::ID,
        accounts: to_metas(accounts),
        data: solana_level_1_token_starter::instruction::CreateTokenAccount {}.data(),
    };
    send(svm, payer, &[], instruction).expect("create_token_account must succeed");
    token_account
}

fn mint_to(svm: &mut LiteSVM, payer: &Keypair, authority: &Keypair, mint: &Pubkey, destination: &Pubkey, amount: u64) {
    let accounts = solana_level_1_token_starter::accounts::MintTokens {
        authority: authority.pubkey(),
        mint: *mint,
        destination: *destination,
        token_program: TOKEN_PROGRAM,
    };
    let instruction = Instruction {
        program_id: solana_level_1_token_starter::ID,
        accounts: to_metas(accounts),
        data: solana_level_1_token_starter::instruction::MintTokens { amount }.data(),
    };
    send(svm, payer, &[authority], instruction).expect("mint_tokens must succeed");
}

fn balance(svm: &LiteSVM, token_account: &Pubkey) -> u64 {
    let account = svm.get_account(token_account).expect("token account must exist");
    TokenAccount::try_deserialize(&mut account.data.as_slice()).expect("token account").amount
}

fn escrow_state(svm: &LiteSVM, address: &Pubkey) -> EscrowState {
    let account = svm.get_account(address).expect("escrow state must exist");
    EscrowState::try_deserialize(&mut account.data.as_slice()).expect("escrow state")
}

fn next_deal_id(svm: &LiteSVM, sender: &Pubkey) -> u64 {
    let account = svm.get_account(&counter_pda(sender)).expect("counter must exist");
    DealCounter::try_deserialize(&mut account.data.as_slice()).expect("counter").next_deal_id
}

fn is_closed(svm: &LiteSVM, address: &Pubkey) -> bool {
    svm.get_account(address).is_none_or(|account| account.lamports == 0)
}

// ---------- escrow instructions ----------

/// Every account an escrow instruction takes. Tests start from the honest
/// values in `World::deal` and overwrite single fields to model an attack.
#[derive(Clone)]
struct DealAccounts {
    sender: Pubkey,
    receiver: Pubkey,
    mint: Pubkey,
    deal_id: u64,
    escrow_state: Pubkey,
    vault: Pubkey,
    sender_token_account: Pubkey,
    receiver_token_account: Pubkey,
}

fn ix(accounts: impl ToAccountMetas, data: Vec<u8>) -> Instruction {
    Instruction { program_id: escrow::ID, accounts: to_metas(accounts), data }
}

fn init_counter_ix(sender: &Pubkey) -> Instruction {
    ix(
        escrow::accounts::InitDealCounter {
            sender: *sender,
            deal_counter: counter_pda(sender),
            system_program: anchor_lang::system_program::ID,
        },
        escrow::instruction::InitDealCounter {}.data(),
    )
}

fn initialize_ix(deal: &DealAccounts, amount: u64) -> Instruction {
    ix(
        escrow::accounts::Initialize {
            sender: deal.sender,
            receiver: deal.receiver,
            mint: deal.mint,
            deal_counter: counter_pda(&deal.sender),
            escrow_state: deal.escrow_state,
            vault: deal.vault,
            token_program: TOKEN_PROGRAM,
            system_program: anchor_lang::system_program::ID,
        },
        escrow::instruction::Initialize { deal_id: deal.deal_id, amount }.data(),
    )
}

fn deposit_ix(deal: &DealAccounts) -> Instruction {
    ix(
        escrow::accounts::Deposit {
            sender: deal.sender,
            escrow_state: deal.escrow_state,
            vault: deal.vault,
            sender_token_account: deal.sender_token_account,
            mint: deal.mint,
            token_program: TOKEN_PROGRAM,
        },
        escrow::instruction::Deposit {}.data(),
    )
}

fn release_ix(deal: &DealAccounts) -> Instruction {
    ix(
        escrow::accounts::Release {
            sender: deal.sender,
            escrow_state: deal.escrow_state,
            receiver: deal.receiver,
            vault: deal.vault,
            receiver_token_account: deal.receiver_token_account,
            mint: deal.mint,
            token_program: TOKEN_PROGRAM,
        },
        escrow::instruction::Release {}.data(),
    )
}

fn cancel_ix(deal: &DealAccounts) -> Instruction {
    ix(
        escrow::accounts::Cancel {
            sender: deal.sender,
            escrow_state: deal.escrow_state,
            vault: deal.vault,
            sender_token_account: deal.sender_token_account,
            mint: deal.mint,
            token_program: TOKEN_PROGRAM,
        },
        escrow::instruction::Cancel {}.data(),
    )
}

// ---------- world ----------

struct World {
    svm: LiteSVM,
    payer: Keypair,
    mint_authority: Keypair,
    sender: Keypair,
    receiver: Keypair,
    attacker: Keypair,
    mint: Pubkey,
    sender_ata: Pubkey,
    receiver_ata: Pubkey,
}

impl World {
    /// A Token-2022 mint, ATAs for sender and receiver, `sender_funds` minted
    /// to the sender, and the sender's deal counter.
    fn new(sender_funds: u64) -> Self {
        let mut svm = LiteSVM::new();
        svm.add_program(solana_level_1_token_starter::ID, &program_bytes("solana_level_1_token_starter"))
            .expect("starter program must load");
        svm.add_program(escrow::ID, &program_bytes("escrow")).expect("escrow program must load");

        let payer = Keypair::new();
        let (mint_authority, sender, receiver, attacker) = (Keypair::new(), Keypair::new(), Keypair::new(), Keypair::new());
        for key in [&payer, &sender, &receiver, &attacker] {
            svm.airdrop(&key.pubkey(), 10_000_000_000).unwrap();
        }

        let mint = create_mint(&mut svm, &payer, &mint_authority);
        let sender_ata = create_ata(&mut svm, &payer, &sender.pubkey(), &mint);
        let receiver_ata = create_ata(&mut svm, &payer, &receiver.pubkey(), &mint);
        if sender_funds > 0 {
            mint_to(&mut svm, &payer, &mint_authority, &mint, &sender_ata, sender_funds);
        }

        let mut world = World { svm, payer, mint_authority, sender, receiver, attacker, mint, sender_ata, receiver_ata };
        let init_counter = init_counter_ix(&world.sender.pubkey());
        world.run(init_counter).expect("init_deal_counter must succeed");
        world
    }

    fn deal(&self, deal_id: u64) -> DealAccounts {
        let escrow_state = escrow_pda(&self.sender.pubkey(), deal_id);
        DealAccounts {
            sender: self.sender.pubkey(),
            receiver: self.receiver.pubkey(),
            mint: self.mint,
            deal_id,
            escrow_state,
            vault: vault_pda(&escrow_state),
            sender_token_account: self.sender_ata,
            receiver_token_account: self.receiver_ata,
        }
    }

    /// Sends `instruction` signed by the sender.
    fn run(&mut self, instruction: Instruction) -> Result<(), TransactionError> {
        let sender = self.sender.insecure_clone();
        send(&mut self.svm, &self.payer, &[&sender], instruction)
    }

    /// Sends `instruction` signed by the attacker instead of the sender.
    fn run_as_attacker(&mut self, instruction: Instruction) -> Result<(), TransactionError> {
        let attacker = self.attacker.insecure_clone();
        send(&mut self.svm, &self.payer, &[&attacker], instruction)
    }

    fn open(&mut self, deal_id: u64) -> DealAccounts {
        let deal = self.deal(deal_id);
        self.run(initialize_ix(&deal, AMOUNT)).expect("initialize must succeed");
        deal
    }

    fn open_and_fund(&mut self, deal_id: u64) -> DealAccounts {
        let deal = self.open(deal_id);
        self.run(deposit_ix(&deal)).expect("deposit must succeed");
        deal
    }

    /// Full raw state (lamports, owner, data) of every account a deal touches.
    fn snapshot(&self, deal: &DealAccounts) -> Vec<Option<impl std::fmt::Debug + PartialEq>> {
        [
            deal.sender,
            deal.receiver,
            self.attacker.pubkey(),
            deal.escrow_state,
            deal.vault,
            deal.sender_token_account,
            deal.receiver_token_account,
            self.sender_ata,
            self.receiver_ata,
            counter_pda(&self.sender.pubkey()),
        ]
        .iter()
        .map(|key| self.svm.get_account(key))
        .collect()
    }

    /// The call must fail with exactly `code` and leave every account of `deal` unchanged.
    fn assert_rejected(
        &mut self,
        deal: &DealAccounts,
        code: u32,
        action: impl FnOnce(&mut World) -> Result<(), TransactionError>,
    ) {
        let before = self.snapshot(deal);
        let result = action(self);
        assert_eq!(result, Err(TransactionError::InstructionError(0, InstructionError::Custom(code))));
        assert!(self.snapshot(deal) == before, "a rejected call must not change any account");
    }
}

// ---------- happy paths ----------

#[test]
fn release_flow_moves_tokens_and_closes_accounts() {
    let mut w = World::new(AMOUNT * 2);
    let sender_lamports = w.svm.get_account(&w.sender.pubkey()).unwrap().lamports;
    assert_eq!(next_deal_id(&w.svm, &w.sender.pubkey()), 0);

    let deal = w.open(0);
    let state = escrow_state(&w.svm, &deal.escrow_state);
    assert_eq!(state.sender, w.sender.pubkey());
    assert_eq!(state.receiver, w.receiver.pubkey());
    assert_eq!(state.mint, w.mint);
    assert_eq!(state.amount, AMOUNT);
    assert_eq!(state.deal_id, 0);
    assert_eq!(state.status, EscrowStatus::Created);
    assert_eq!(balance(&w.svm, &deal.vault), 0);
    assert_eq!(next_deal_id(&w.svm, &w.sender.pubkey()), 1);

    w.run(deposit_ix(&deal)).unwrap();
    assert_eq!(escrow_state(&w.svm, &deal.escrow_state).status, EscrowStatus::Funded);
    assert_eq!(balance(&w.svm, &deal.vault), AMOUNT);
    assert_eq!(balance(&w.svm, &w.sender_ata), AMOUNT);

    w.run(release_ix(&deal)).unwrap();
    assert_eq!(balance(&w.svm, &w.receiver_ata), AMOUNT);
    assert_eq!(balance(&w.svm, &w.sender_ata), AMOUNT);
    assert!(is_closed(&w.svm, &deal.escrow_state));
    assert!(is_closed(&w.svm, &deal.vault));
    // Rent of state and vault is back with the sender; the payer paid all fees.
    assert_eq!(w.svm.get_account(&w.sender.pubkey()).unwrap().lamports, sender_lamports);
}

#[test]
fn cancel_after_deposit_refunds_sender() {
    let mut w = World::new(AMOUNT);
    let sender_lamports = w.svm.get_account(&w.sender.pubkey()).unwrap().lamports;
    let deal = w.open_and_fund(0);
    assert_eq!(balance(&w.svm, &w.sender_ata), 0);

    w.run(cancel_ix(&deal)).unwrap();
    assert_eq!(balance(&w.svm, &w.sender_ata), AMOUNT);
    assert_eq!(balance(&w.svm, &w.receiver_ata), 0);
    assert!(is_closed(&w.svm, &deal.escrow_state));
    assert!(is_closed(&w.svm, &deal.vault));
    assert_eq!(w.svm.get_account(&w.sender.pubkey()).unwrap().lamports, sender_lamports);
}

#[test]
fn cancel_before_deposit_closes_accounts() {
    let mut w = World::new(AMOUNT);
    let deal = w.open(0);

    w.run(cancel_ix(&deal)).unwrap();
    assert_eq!(balance(&w.svm, &w.sender_ata), AMOUNT);
    assert!(is_closed(&w.svm, &deal.escrow_state));
    assert!(is_closed(&w.svm, &deal.vault));
}

#[test]
fn deal_ids_are_sequential_per_sender() {
    let mut w = World::new(AMOUNT * 2);
    let first = w.open_and_fund(0);
    let second = w.open_and_fund(1);
    assert_ne!(first.escrow_state, second.escrow_state);
    assert_eq!(next_deal_id(&w.svm, &w.sender.pubkey()), 2);

    w.run(release_ix(&first)).unwrap();
    assert_eq!(escrow_state(&w.svm, &second.escrow_state).status, EscrowStatus::Funded);
    assert_eq!(balance(&w.svm, &second.vault), AMOUNT);
}

#[test]
fn tokens_sent_into_vault_by_third_party_do_not_lock_release() {
    let mut w = World::new(AMOUNT);
    let deal = w.open_and_fund(0);
    // Anyone can transfer into the vault; here the mint authority mints straight into it.
    let (payer, authority) = (w.payer.insecure_clone(), w.mint_authority.insecure_clone());
    mint_to(&mut w.svm, &payer, &authority, &w.mint, &deal.vault, 7);

    w.run(release_ix(&deal)).unwrap();
    assert_eq!(balance(&w.svm, &w.receiver_ata), AMOUNT + 7);
    assert!(is_closed(&w.svm, &deal.vault));
}

#[test]
fn tokens_sent_into_vault_by_third_party_do_not_lock_cancel() {
    let mut w = World::new(AMOUNT);
    let deal = w.open(0);
    let (payer, authority) = (w.payer.insecure_clone(), w.mint_authority.insecure_clone());
    mint_to(&mut w.svm, &payer, &authority, &w.mint, &deal.vault, 7);

    w.run(cancel_ix(&deal)).unwrap();
    assert_eq!(balance(&w.svm, &w.sender_ata), AMOUNT + 7);
    assert!(is_closed(&w.svm, &deal.vault));
}

// ---------- initialize ----------

#[test]
fn fails_on_zero_amount() {
    let mut w = World::new(AMOUNT);
    let deal = w.deal(0);
    w.assert_rejected(&deal, EscrowError::AmountMustBePositive.into(), |w| w.run(initialize_ix(&deal, 0)));
    assert!(is_closed(&w.svm, &deal.escrow_state));
    assert_eq!(next_deal_id(&w.svm, &w.sender.pubkey()), 0);
}

#[test]
fn fails_when_receiver_is_sender() {
    let mut w = World::new(AMOUNT);
    let deal = DealAccounts { receiver: w.sender.pubkey(), ..w.deal(0) };
    w.assert_rejected(&deal, EscrowError::SameSenderAndReceiver.into(), |w| w.run(initialize_ix(&deal, AMOUNT)));
    assert!(is_closed(&w.svm, &deal.escrow_state));
    assert_eq!(next_deal_id(&w.svm, &w.sender.pubkey()), 0);
}

#[test]
fn fails_to_reopen_deal_id_after_release() {
    let mut w = World::new(AMOUNT * 2);
    let deal = w.open_and_fund(0);
    w.run(release_ix(&deal)).unwrap();
    assert!(is_closed(&w.svm, &deal.escrow_state));

    w.assert_rejected(&deal, EscrowError::InvalidDealId.into(), |w| w.run(initialize_ix(&deal, AMOUNT)));
    assert!(is_closed(&w.svm, &deal.escrow_state));
    assert_eq!(next_deal_id(&w.svm, &w.sender.pubkey()), 1);
}

#[test]
fn fails_to_reopen_deal_id_after_cancel() {
    let mut w = World::new(AMOUNT);
    let deal = w.open(0);
    w.run(cancel_ix(&deal)).unwrap();

    w.assert_rejected(&deal, EscrowError::InvalidDealId.into(), |w| w.run(initialize_ix(&deal, AMOUNT)));
    assert!(is_closed(&w.svm, &deal.escrow_state));
    assert_eq!(next_deal_id(&w.svm, &w.sender.pubkey()), 1);
}

#[test]
fn fails_to_skip_ahead_in_deal_ids() {
    let mut w = World::new(AMOUNT);
    let deal = w.deal(5);
    w.assert_rejected(&deal, EscrowError::InvalidDealId.into(), |w| w.run(initialize_ix(&deal, AMOUNT)));
    assert!(is_closed(&w.svm, &deal.escrow_state));
    assert_eq!(next_deal_id(&w.svm, &w.sender.pubkey()), 0);
}

#[test]
fn fails_to_reset_deal_counter() {
    let mut w = World::new(AMOUNT);
    w.open(0);
    let deal = w.deal(1);
    w.assert_rejected(&deal, ACCOUNT_ALREADY_IN_USE, |w| {
        let instruction = init_counter_ix(&w.sender.pubkey());
        w.run(instruction)
    });
    assert_eq!(next_deal_id(&w.svm, &w.sender.pubkey()), 1);
}

// ---------- deposit ----------

#[test]
fn fails_to_deposit_with_insufficient_balance() {
    let mut w = World::new(AMOUNT - 1);
    let deal = w.open(0);
    w.assert_rejected(&deal, INSUFFICIENT_FUNDS, |w| w.run(deposit_ix(&deal)));
    assert_eq!(escrow_state(&w.svm, &deal.escrow_state).status, EscrowStatus::Created);
    assert_eq!(balance(&w.svm, &deal.vault), 0);
    assert_eq!(balance(&w.svm, &w.sender_ata), AMOUNT - 1);
}

#[test]
fn fails_to_deposit_twice() {
    let mut w = World::new(AMOUNT * 2);
    let deal = w.open_and_fund(0);
    w.assert_rejected(&deal, EscrowError::InvalidStateTransition.into(), |w| w.run(deposit_ix(&deal)));
    assert_eq!(balance(&w.svm, &deal.vault), AMOUNT);
    assert_eq!(balance(&w.svm, &w.sender_ata), AMOUNT);
}

#[test]
fn fails_to_deposit_with_substituted_mint() {
    let mut w = World::new(AMOUNT);
    let deal = w.open(0);
    let (payer, authority) = (w.payer.insecure_clone(), w.mint_authority.insecure_clone());
    let other_mint = create_mint(&mut w.svm, &payer, &authority);
    let other_ata = create_ata(&mut w.svm, &payer, &w.sender.pubkey(), &other_mint);
    mint_to(&mut w.svm, &payer, &authority, &other_mint, &other_ata, AMOUNT);

    let forged = DealAccounts { mint: other_mint, sender_token_account: other_ata, ..deal.clone() };
    w.assert_rejected(&forged, EscrowError::MintMismatch.into(), |w| w.run(deposit_ix(&forged)));
    assert_eq!(escrow_state(&w.svm, &deal.escrow_state).status, EscrowStatus::Created);
    assert_eq!(balance(&w.svm, &deal.vault), 0);
    assert_eq!(balance(&w.svm, &other_ata), AMOUNT);
}

// ---------- release ----------

#[test]
fn fails_to_release_before_deposit() {
    let mut w = World::new(AMOUNT);
    let deal = w.open(0);
    w.assert_rejected(&deal, EscrowError::InvalidStateTransition.into(), |w| w.run(release_ix(&deal)));
    assert_eq!(escrow_state(&w.svm, &deal.escrow_state).status, EscrowStatus::Created);
}

#[test]
fn fails_to_release_twice() {
    let mut w = World::new(AMOUNT);
    let deal = w.open_and_fund(0);
    w.run(release_ix(&deal)).unwrap();
    assert_eq!(balance(&w.svm, &w.receiver_ata), AMOUNT);

    w.assert_rejected(&deal, ErrorCode::AccountNotInitialized.into(), |w| w.run(release_ix(&deal)));
    assert_eq!(balance(&w.svm, &w.receiver_ata), AMOUNT);
}

#[test]
fn fails_to_cancel_after_release() {
    let mut w = World::new(AMOUNT);
    let deal = w.open_and_fund(0);
    w.run(release_ix(&deal)).unwrap();

    w.assert_rejected(&deal, ErrorCode::AccountNotInitialized.into(), |w| w.run(cancel_ix(&deal)));
    assert_eq!(balance(&w.svm, &w.sender_ata), 0);
    assert_eq!(balance(&w.svm, &w.receiver_ata), AMOUNT);
}

#[test]
fn fails_to_release_by_non_sender() {
    let mut w = World::new(AMOUNT);
    let deal = w.open_and_fund(0);
    let forged = DealAccounts { sender: w.attacker.pubkey(), ..deal.clone() };
    w.assert_rejected(&forged, EscrowError::Unauthorized.into(), |w| w.run_as_attacker(release_ix(&forged)));
    assert_eq!(escrow_state(&w.svm, &deal.escrow_state).status, EscrowStatus::Funded);
    assert_eq!(balance(&w.svm, &deal.vault), AMOUNT);
}

#[test]
fn fails_to_release_with_substituted_mint() {
    let mut w = World::new(AMOUNT);
    let deal = w.open_and_fund(0);
    let (payer, authority) = (w.payer.insecure_clone(), w.mint_authority.insecure_clone());
    let other_mint = create_mint(&mut w.svm, &payer, &authority);
    let other_receiver_ata = create_ata(&mut w.svm, &payer, &w.receiver.pubkey(), &other_mint);

    let forged = DealAccounts { mint: other_mint, receiver_token_account: other_receiver_ata, ..deal.clone() };
    w.assert_rejected(&forged, EscrowError::MintMismatch.into(), |w| w.run(release_ix(&forged)));
    assert_eq!(escrow_state(&w.svm, &deal.escrow_state).status, EscrowStatus::Funded);
    assert_eq!(balance(&w.svm, &deal.vault), AMOUNT);
}

#[test]
fn fails_to_release_to_substituted_receiver() {
    let mut w = World::new(AMOUNT);
    let deal = w.open_and_fund(0);
    let payer = w.payer.insecure_clone();
    let attacker_ata = create_ata(&mut w.svm, &payer, &w.attacker.pubkey(), &w.mint);

    let forged = DealAccounts { receiver: w.attacker.pubkey(), receiver_token_account: attacker_ata, ..deal.clone() };
    w.assert_rejected(&forged, EscrowError::ReceiverMismatch.into(), |w| w.run(release_ix(&forged)));
    assert_eq!(balance(&w.svm, &attacker_ata), 0);
    assert_eq!(balance(&w.svm, &deal.vault), AMOUNT);
}

#[test]
fn fails_to_release_into_token_account_of_someone_else() {
    let mut w = World::new(AMOUNT);
    let deal = w.open_and_fund(0);
    let payer = w.payer.insecure_clone();
    let attacker_ata = create_ata(&mut w.svm, &payer, &w.attacker.pubkey(), &w.mint);

    let forged = DealAccounts { receiver_token_account: attacker_ata, ..deal.clone() };
    w.assert_rejected(&forged, ErrorCode::ConstraintTokenOwner.into(), |w| w.run(release_ix(&forged)));
    assert_eq!(balance(&w.svm, &attacker_ata), 0);
    assert_eq!(balance(&w.svm, &deal.vault), AMOUNT);
}

#[test]
fn fails_to_release_into_non_ata_account_of_receiver() {
    let mut w = World::new(AMOUNT);
    let deal = w.open_and_fund(0);
    // Same mint and same owner (the receiver), but not the canonical ATA address.
    let non_ata = Keypair::new().pubkey();
    let receiver_ata_account = w.svm.get_account(&w.receiver_ata).unwrap();
    w.svm.set_account(non_ata, receiver_ata_account).unwrap();

    let forged = DealAccounts { receiver_token_account: non_ata, ..deal.clone() };
    w.assert_rejected(&forged, ErrorCode::ConstraintAssociated.into(), |w| w.run(release_ix(&forged)));
    assert_eq!(balance(&w.svm, &non_ata), 0);
    assert_eq!(balance(&w.svm, &deal.vault), AMOUNT);
}

// ---------- cancel ----------

#[test]
fn fails_to_cancel_by_non_sender() {
    let mut w = World::new(AMOUNT);
    let deal = w.open_and_fund(0);
    let payer = w.payer.insecure_clone();
    let attacker_ata = create_ata(&mut w.svm, &payer, &w.attacker.pubkey(), &w.mint);

    let forged = DealAccounts { sender: w.attacker.pubkey(), sender_token_account: attacker_ata, ..deal.clone() };
    w.assert_rejected(&forged, EscrowError::Unauthorized.into(), |w| w.run_as_attacker(cancel_ix(&forged)));
    assert_eq!(escrow_state(&w.svm, &deal.escrow_state).status, EscrowStatus::Funded);
    assert_eq!(balance(&w.svm, &deal.vault), AMOUNT);
}

#[test]
fn fails_to_cancel_twice() {
    let mut w = World::new(AMOUNT);
    let deal = w.open_and_fund(0);
    w.run(cancel_ix(&deal)).unwrap();

    w.assert_rejected(&deal, ErrorCode::AccountNotInitialized.into(), |w| w.run(cancel_ix(&deal)));
    assert_eq!(balance(&w.svm, &w.sender_ata), AMOUNT);
}
