use anchor_lang::{AccountDeserialize, InstructionData, ToAccountMetas};
use anchor_spl::token_2022::{Mint, TokenAccount};
use litesvm::LiteSVM;
use solana_keypair::Keypair;
use solana_message::{AccountMeta, Instruction, Message};
use solana_signer::Signer;
use solana_transaction::Transaction;
use std::{fs, path::PathBuf};
use anchor_lang::prelude::Pubkey;
use escrow::state::{EscrowState, EscrowStatus};

const DECIMALS: u8 = 6;
const TOKEN_PROGRAM: Pubkey = anchor_spl::token_2022::ID;

fn token_program_bytes() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/deploy/solana_level_1_token_starter.so");
    fs::read(&path).unwrap_or_else(|error| panic!("Could not read {}: {error}", path.display()))
}

fn escrow_program_bytes() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/deploy/escrow.so");
    fs::read(&path).unwrap_or_else(|error| panic!("Could not read {}: {error}", path.display()))
}

fn setup_svm() -> (LiteSVM, Keypair) {
    let mut svm = LiteSVM::new();
    svm.add_program(solana_level_1_token_starter::ID, &token_program_bytes()).unwrap();
    svm.add_program(escrow::ID, &escrow_program_bytes()).unwrap();
    let payer = Keypair::new();
    svm.airdrop(&payer.pubkey(), 10_000_000_000).unwrap();
    (svm, payer)
}

fn get_ata(wallet: &Pubkey, mint: &Pubkey, token_program: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[&wallet.to_bytes(), &token_program.to_bytes(), &mint.to_bytes()],
        &anchor_spl::associated_token::ID,
    ).0
}

fn get_escrow_pda(sender: &Pubkey, deal_id: u64) -> Pubkey {
    Pubkey::find_program_address(
        &[b"escrow", sender.as_ref(), &deal_id.to_le_bytes()],
        &escrow::ID,
    ).0
}

fn get_vault_pda(escrow: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[b"vault", escrow.as_ref()],
        &escrow::ID,
    ).0
}

fn create_token(svm: &mut LiteSVM, payer: &Keypair, authority: &Keypair, mint: &Keypair) {
    let accounts = solana_level_1_token_starter::accounts::CreateToken {
        payer: payer.pubkey(), authority: authority.pubkey(), mint: mint.pubkey(),
        token_program: TOKEN_PROGRAM, system_program: anchor_lang::system_program::ID,
    };
    let instruction = Instruction {
        program_id: solana_level_1_token_starter::ID,
        accounts: accounts.to_account_metas(None).into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable }).collect(),
        data: solana_level_1_token_starter::instruction::CreateToken { decimals: DECIMALS }.data(),
    };
    let blockhash = svm.latest_blockhash();
    let transaction = Transaction::new(&[payer, authority, mint], Message::new(&[instruction], Some(&payer.pubkey())), blockhash);
    svm.send_transaction(transaction).unwrap();
}

fn create_token_account(svm: &mut LiteSVM, payer: &Keypair, owner: &Pubkey, mint: &Pubkey) -> Pubkey {
    let token_account = get_ata(owner, mint, &TOKEN_PROGRAM);
    let accounts = solana_level_1_token_starter::accounts::CreateTokenAccount {
        payer: payer.pubkey(), owner: *owner, mint: *mint, token_account,
        token_program: TOKEN_PROGRAM, associated_token_program: anchor_spl::associated_token::ID,
        system_program: anchor_lang::system_program::ID,
    };
    let instruction = Instruction {
        program_id: solana_level_1_token_starter::ID,
        accounts: accounts.to_account_metas(None).into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable }).collect(),
        data: solana_level_1_token_starter::instruction::CreateTokenAccount {}.data(),
    };
    let blockhash = svm.latest_blockhash();
    let transaction = Transaction::new(&[payer], Message::new(&[instruction], Some(&payer.pubkey())), blockhash);
    svm.send_transaction(transaction).unwrap();
    token_account
}

fn mint_tokens(svm: &mut LiteSVM, payer: &Keypair, authority: &Keypair, mint: &Pubkey, destination: &Pubkey, amount: u64) {
    let accounts = solana_level_1_token_starter::accounts::MintTokens {
        authority: authority.pubkey(), mint: *mint, destination: *destination, token_program: TOKEN_PROGRAM,
    };
    let instruction = Instruction {
        program_id: solana_level_1_token_starter::ID,
        accounts: accounts.to_account_metas(None).into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable }).collect(),
        data: solana_level_1_token_starter::instruction::MintTokens { amount }.data(),
    };
    let blockhash = svm.latest_blockhash();
    let transaction = Transaction::new(&[payer, authority], Message::new(&[instruction], Some(&payer.pubkey())), blockhash);
    svm.send_transaction(transaction).unwrap();
}

fn escrow_initialize(svm: &mut LiteSVM, payer: &Keypair, sender: &Keypair, receiver: &Pubkey, mint: &Pubkey, deal_id: u64, amount: u64) -> Result<(), solana_transaction::TransactionError> {
    let escrow_state = get_escrow_pda(&sender.pubkey(), deal_id);
    let vault = get_vault_pda(&escrow_state);
    let accounts = escrow::accounts::Initialize {
        sender: sender.pubkey(), receiver: *receiver, mint: *mint, escrow_state, vault,
        token_program: TOKEN_PROGRAM, system_program: anchor_lang::system_program::ID,
    };
    let instruction = Instruction {
        program_id: escrow::ID,
        accounts: accounts.to_account_metas(None).into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable }).collect(),
        data: escrow::instruction::Initialize { deal_id, amount }.data(),
    };
    let blockhash = svm.latest_blockhash();
    let transaction = Transaction::new(&[payer, sender], Message::new(&[instruction], Some(&payer.pubkey())), blockhash);
    svm.send_transaction(transaction)
}

fn escrow_deposit(svm: &mut LiteSVM, payer: &Keypair, sender: &Keypair, mint: &Pubkey, deal_id: u64) -> Result<(), solana_transaction::TransactionError> {
    let escrow_state = get_escrow_pda(&sender.pubkey(), deal_id);
    let vault = get_vault_pda(&escrow_state);
    let sender_token_account = get_ata(&sender.pubkey(), mint, &TOKEN_PROGRAM);
    let accounts = escrow::accounts::Deposit {
        sender: sender.pubkey(), escrow_state, vault, sender_token_account, mint: *mint, token_program: TOKEN_PROGRAM,
    };
    let instruction = Instruction {
        program_id: escrow::ID,
        accounts: accounts.to_account_metas(None).into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable }).collect(),
        data: escrow::instruction::Deposit {}.data(),
    };
    let blockhash = svm.latest_blockhash();
    let transaction = Transaction::new(&[payer, sender], Message::new(&[instruction], Some(&payer.pubkey())), blockhash);
    svm.send_transaction(transaction)
}

fn escrow_release(svm: &mut LiteSVM, payer: &Keypair, sender: &Keypair, receiver: &Pubkey, mint: &Pubkey, deal_id: u64) -> Result<(), solana_transaction::TransactionError> {
    let escrow_state = get_escrow_pda(&sender.pubkey(), deal_id);
    let vault = get_vault_pda(&escrow_state);
    let receiver_token_account = get_ata(receiver, mint, &TOKEN_PROGRAM);
    let accounts = escrow::accounts::Release {
        sender: sender.pubkey(), escrow_state, receiver: *receiver, vault, receiver_token_account, mint: *mint, token_program: TOKEN_PROGRAM,
    };
    let instruction = Instruction {
        program_id: escrow::ID,
        accounts: accounts.to_account_metas(None).into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable }).collect(),
        data: escrow::instruction::Release {}.data(),
    };
    let blockhash = svm.latest_blockhash();
    let transaction = Transaction::new(&[payer, sender], Message::new(&[instruction], Some(&payer.pubkey())), blockhash);
    svm.send_transaction(transaction)
}

fn escrow_cancel(svm: &mut LiteSVM, payer: &Keypair, sender: &Keypair, mint: &Pubkey, deal_id: u64) -> Result<(), solana_transaction::TransactionError> {
    let escrow_state = get_escrow_pda(&sender.pubkey(), deal_id);
    let vault = get_vault_pda(&escrow_state);
    let sender_token_account = get_ata(&sender.pubkey(), mint, &TOKEN_PROGRAM);
    let accounts = escrow::accounts::Cancel {
        sender: sender.pubkey(), escrow_state, vault, sender_token_account, mint: *mint, token_program: TOKEN_PROGRAM,
    };
    let instruction = Instruction {
        program_id: escrow::ID,
        accounts: accounts.to_account_metas(None).into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable }).collect(),
        data: escrow::instruction::Cancel {}.data(),
    };
    let blockhash = svm.latest_blockhash();
    let transaction = Transaction::new(&[payer, sender], Message::new(&[instruction], Some(&payer.pubkey())), blockhash);
    svm.send_transaction(transaction)
}

#[test]
fn successful_release_flow() {
    let (mut svm, payer) = setup_svm();
    let mint_authority = Keypair::new();
    let mint = Keypair::new();
    let sender = Keypair::new();
    let receiver = Keypair::new();
    let deal_id = 1;
    let amount = 100_000;

    svm.airdrop(&sender.pubkey(), 1_000_000_000).unwrap();

    create_token(&mut svm, &payer, &mint_authority, &mint);
    let sender_ata = create_token_account(&mut svm, &payer, &sender.pubkey(), &mint.pubkey());
    let receiver_ata = create_token_account(&mut svm, &payer, &receiver.pubkey(), &mint.pubkey());
    mint_tokens(&mut svm, &payer, &mint_authority, &mint.pubkey(), &sender_ata, amount * 2);

    escrow_initialize(&mut svm, &payer, &sender, &receiver.pubkey(), &mint.pubkey(), deal_id, amount).unwrap();
    
    let escrow_pda = get_escrow_pda(&sender.pubkey(), deal_id);
    let state_bytes = svm.get_account(&escrow_pda).unwrap().data;
    let state = EscrowState::try_deserialize(&mut state_bytes.as_slice()).unwrap();
    assert_eq!(state.status, EscrowStatus::Created);

    escrow_deposit(&mut svm, &payer, &sender, &mint.pubkey(), deal_id).unwrap();
    let state_bytes = svm.get_account(&escrow_pda).unwrap().data;
    let state = EscrowState::try_deserialize(&mut state_bytes.as_slice()).unwrap();
    assert_eq!(state.status, EscrowStatus::Funded);

    escrow_release(&mut svm, &payer, &sender, &receiver.pubkey(), &mint.pubkey(), deal_id).unwrap();

    // Check receiver has tokens
    let receiver_ata_data = svm.get_account(&receiver_ata).unwrap().data;
    let receiver_ata_state = TokenAccount::try_deserialize(&mut receiver_ata_data.as_slice()).unwrap();
    assert_eq!(receiver_ata_state.amount, amount);

    // Escrow state should be closed
    assert!(svm.get_account(&escrow_pda).is_none());
}

#[test]
fn successful_cancel_flow() {
    let (mut svm, payer) = setup_svm();
    let mint_authority = Keypair::new();
    let mint = Keypair::new();
    let sender = Keypair::new();
    let receiver = Keypair::new();
    let deal_id = 2;
    let amount = 50_000;

    svm.airdrop(&sender.pubkey(), 1_000_000_000).unwrap();

    create_token(&mut svm, &payer, &mint_authority, &mint);
    let sender_ata = create_token_account(&mut svm, &payer, &sender.pubkey(), &mint.pubkey());
    mint_tokens(&mut svm, &payer, &mint_authority, &mint.pubkey(), &sender_ata, amount);

    escrow_initialize(&mut svm, &payer, &sender, &receiver.pubkey(), &mint.pubkey(), deal_id, amount).unwrap();
    escrow_deposit(&mut svm, &payer, &sender, &mint.pubkey(), deal_id).unwrap();

    let sender_ata_data = svm.get_account(&sender_ata).unwrap().data;
    let sender_ata_state = TokenAccount::try_deserialize(&mut sender_ata_data.as_slice()).unwrap();
    assert_eq!(sender_ata_state.amount, 0); // tokens are in vault

    escrow_cancel(&mut svm, &payer, &sender, &mint.pubkey(), deal_id).unwrap();

    // Check sender got tokens back
    let sender_ata_data2 = svm.get_account(&sender_ata).unwrap().data;
    let sender_ata_state2 = TokenAccount::try_deserialize(&mut sender_ata_data2.as_slice()).unwrap();
    assert_eq!(sender_ata_state2.amount, amount);

    let escrow_pda = get_escrow_pda(&sender.pubkey(), deal_id);
    assert!(svm.get_account(&escrow_pda).is_none());
}

#[test]
fn fails_on_zero_amount() {
    let (mut svm, payer) = setup_svm();
    let mint = Keypair::new();
    let sender = Keypair::new();
    let receiver = Keypair::new();
    svm.airdrop(&sender.pubkey(), 1_000_000_000).unwrap();
    let result = escrow_initialize(&mut svm, &payer, &sender, &receiver.pubkey(), &mint.pubkey(), 3, 0);
    assert!(result.is_err());
}

#[test]
fn fails_on_wrong_receiver_in_init() {
    let (mut svm, payer) = setup_svm();
    let mint = Keypair::new();
    let sender = Keypair::new();
    svm.airdrop(&sender.pubkey(), 1_000_000_000).unwrap();
    let result = escrow_initialize(&mut svm, &payer, &sender, &sender.pubkey(), &mint.pubkey(), 4, 100);
    assert!(result.is_err());
}

#[test]
fn fails_on_unauthorized_release() {
    let (mut svm, payer) = setup_svm();
    let mint_authority = Keypair::new();
    let mint = Keypair::new();
    let sender = Keypair::new();
    let receiver = Keypair::new();
    let deal_id = 5;

    svm.airdrop(&sender.pubkey(), 1_000_000_000).unwrap();

    create_token(&mut svm, &payer, &mint_authority, &mint);
    let sender_ata = create_token_account(&mut svm, &payer, &sender.pubkey(), &mint.pubkey());
    create_token_account(&mut svm, &payer, &receiver.pubkey(), &mint.pubkey());
    mint_tokens(&mut svm, &payer, &mint_authority, &mint.pubkey(), &sender_ata, 100_000);

    escrow_initialize(&mut svm, &payer, &sender, &receiver.pubkey(), &mint.pubkey(), deal_id, 100_000).unwrap();
    escrow_deposit(&mut svm, &payer, &sender, &mint.pubkey(), deal_id).unwrap();

    let fake_sender = Keypair::new();
    svm.airdrop(&fake_sender.pubkey(), 1_000_000_000).unwrap();
    let result = escrow_release(&mut svm, &payer, &fake_sender, &receiver.pubkey(), &mint.pubkey(), deal_id);
    assert!(result.is_err());
}

#[test]
fn fails_on_release_before_fund() {
    let (mut svm, payer) = setup_svm();
    let mint_authority = Keypair::new();
    let mint = Keypair::new();
    let sender = Keypair::new();
    let receiver = Keypair::new();
    let deal_id = 6;

    svm.airdrop(&sender.pubkey(), 1_000_000_000).unwrap();

    create_token(&mut svm, &payer, &mint_authority, &mint);
    create_token_account(&mut svm, &payer, &receiver.pubkey(), &mint.pubkey());

    escrow_initialize(&mut svm, &payer, &sender, &receiver.pubkey(), &mint.pubkey(), deal_id, 100_000).unwrap();

    let result = escrow_release(&mut svm, &payer, &sender, &receiver.pubkey(), &mint.pubkey(), deal_id);
    assert!(result.is_err());
}
