use anchor_lang::{AccountDeserialize, InstructionData, ToAccountMetas};
use anchor_spl::token_interface::{Mint, TokenAccount};
use solana_instruction_error::InstructionError;
use litesvm::LiteSVM;
use solana_keypair::Keypair;
use solana_message::{AccountMeta, Instruction, Message};
use solana_signer::Signer;
use solana_level_1_token_starter::error::TokenStarterError;
use solana_transaction::{Transaction, TransactionError};
use std::{fs, path::PathBuf};
use anchor_lang::{error::ErrorCode, prelude::Pubkey};

const DECIMALS: u8 = 6;

fn program_bytes() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/deploy/solana_level_1_token_starter.so");
    fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "Build the program with `anchor build` before running tests. Could not read {}: {error}",
            path.display()
        )
    })
}

fn setup_svm() -> (LiteSVM, Keypair) {
    let mut svm = LiteSVM::new();
    svm.add_program(solana_level_1_token_starter::ID, &program_bytes())
        .expect("program must load");
    let payer = Keypair::new();
    svm.airdrop(&payer.pubkey(), 10_000_000_000).unwrap();
    (svm, payer)
}

fn get_ata(wallet: &Pubkey, mint: &Pubkey, token_program: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[
            &wallet.to_bytes(),
            &token_program.to_bytes(),
            &mint.to_bytes(),
        ],
        &anchor_spl::associated_token::ID,
    )
    .0
}

fn create_token(
    svm: &mut LiteSVM,
    payer: &Keypair,
    authority: &Keypair,
    mint: &Keypair,
    token_program: Pubkey,
) {
    let accounts = solana_level_1_token_starter::accounts::CreateToken {
        payer: payer.pubkey(),
        authority: authority.pubkey(),
        mint: mint.pubkey(),
        token_program,
        system_program: anchor_lang::system_program::ID,
    };
    
    let instruction = Instruction {
        program_id: solana_level_1_token_starter::ID,
        accounts: accounts
            .to_account_metas(None)
            .into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable })
            .collect(),
        data: solana_level_1_token_starter::instruction::CreateToken { decimals: DECIMALS }.data(),
    };
    
    let blockhash = svm.latest_blockhash();
    let message = Message::new(&[instruction], Some(&payer.pubkey()));
    let transaction = Transaction::new(&[payer, authority, mint], message, blockhash);
    svm.send_transaction(transaction).expect("create_token must succeed");
}

fn create_token_account(
    svm: &mut LiteSVM,
    payer: &Keypair,
    owner: &Pubkey,
    mint: &Pubkey,
    token_program: Pubkey,
) -> Pubkey {
    let token_account = get_ata(owner, mint, &token_program);
    let accounts = solana_level_1_token_starter::accounts::CreateTokenAccount {
        payer: payer.pubkey(),
        owner: *owner,
        mint: *mint,
        token_account,
        token_program,
        associated_token_program: anchor_spl::associated_token::ID,
        system_program: anchor_lang::system_program::ID,
    };
    
    let instruction = Instruction {
        program_id: solana_level_1_token_starter::ID,
        accounts: accounts
            .to_account_metas(None)
            .into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable })
            .collect(),
        data: solana_level_1_token_starter::instruction::CreateTokenAccount {}.data(),
    };
    
    let blockhash = svm.latest_blockhash();
    let message = Message::new(&[instruction], Some(&payer.pubkey()));
    let transaction = Transaction::new(&[payer], message, blockhash);
    svm.send_transaction(transaction).expect("create_token_account must succeed");
    
    token_account
}

fn mint_tokens(
    svm: &mut LiteSVM,
    payer: &Keypair,
    authority: &Keypair,
    mint: &Pubkey,
    destination: &Pubkey,
    token_program: Pubkey,
    amount: u64,
) -> Result<(), TransactionError> {
    let accounts = solana_level_1_token_starter::accounts::MintTokens {
        authority: authority.pubkey(),
        mint: *mint,
        destination: *destination,
        token_program,
    };
    
    let instruction = Instruction {
        program_id: solana_level_1_token_starter::ID,
        accounts: accounts
            .to_account_metas(None)
            .into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable })
            .collect(),
        data: solana_level_1_token_starter::instruction::MintTokens { amount }.data(),
    };
    
    let blockhash = svm.latest_blockhash();
    let message = Message::new(&[instruction], Some(&payer.pubkey()));
    let transaction = Transaction::new(&[payer, authority], message, blockhash);
    svm.send_transaction(transaction)
        .map(|_| ())
        .map_err(|failed| failed.err)
}

fn transfer_tokens(
    svm: &mut LiteSVM,
    payer: &Keypair,
    authority: &Keypair,
    mint: &Pubkey,
    source: &Pubkey,
    destination: &Pubkey,
    token_program: Pubkey,
    amount: u64,
) -> Result<(), TransactionError> {
    let accounts = solana_level_1_token_starter::accounts::TransferTokens {
        authority: authority.pubkey(),
        mint: *mint,
        source: *source,
        destination: *destination,
        token_program,
    };
    
    let instruction = Instruction {
        program_id: solana_level_1_token_starter::ID,
        accounts: accounts
            .to_account_metas(None)
            .into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable })
            .collect(),
        data: solana_level_1_token_starter::instruction::TransferTokens { amount }.data(),
    };
    
    let blockhash = svm.latest_blockhash();
    let message = Message::new(&[instruction], Some(&payer.pubkey()));
    let transaction = Transaction::new(&[payer, authority], message, blockhash);
    svm.send_transaction(transaction)
        .map(|_| ())
        .map_err(|failed| failed.err)
}

fn token_amount(svm: &LiteSVM, token_account: &Pubkey) -> u64 {
    let account = svm.get_account(token_account).expect("token account must exist");
    TokenAccount::try_deserialize(&mut account.data.as_slice())
        .expect("deserialize account")
        .amount
}

fn mint_supply(svm: &LiteSVM, mint: &Pubkey) -> u64 {
    let account = svm.get_account(mint).expect("mint must exist");
    Mint::try_deserialize(&mut account.data.as_slice())
        .expect("deserialize mint")
        .supply
}

/// Runs an instruction that must fail with exactly `code`, then checks that
/// no listed token balance or mint supply has changed.
fn assert_rejected(
    svm: &mut LiteSVM,
    token_accounts: &[Pubkey],
    mints: &[Pubkey],
    code: u32,
    action: impl FnOnce(&mut LiteSVM) -> Result<(), TransactionError>,
) {
    let snapshot = |svm: &LiteSVM| {
        let balances: Vec<u64> = token_accounts.iter().map(|key| token_amount(svm, key)).collect();
        let supplies: Vec<u64> = mints.iter().map(|key| mint_supply(svm, key)).collect();
        (balances, supplies)
    };

    let before = snapshot(svm);
    let result = action(svm);
    assert_eq!(
        result,
        Err(TransactionError::InstructionError(0, InstructionError::Custom(code)))
    );
    assert_eq!(snapshot(svm), before);
}

#[test]
fn creates_token_2022_mint() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();

    create_token(&mut svm, &payer, &authority, &mint, token_program);

    let mint_account = svm.get_account(&mint.pubkey()).expect("mint must exist");
    assert_eq!(mint_account.owner, token_program);
    assert!(!mint_account.data.is_empty());

    let mut data_slice = mint_account.data.as_slice();
    let mint_state = Mint::try_deserialize(&mut data_slice).expect("deserialize mint");
    assert_eq!(mint_state.decimals, DECIMALS);
    assert_eq!(mint_state.mint_authority.unwrap(), authority.pubkey());
    assert_eq!(mint_state.supply, 0);
}

#[test]
fn creates_associated_token_account() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    
    create_token(&mut svm, &payer, &authority, &mint, token_program);
    
    let owner = Keypair::new();
    let token_account = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint.pubkey(), token_program);

    let acc_info = svm.get_account(&token_account).expect("account must exist");
    assert_eq!(acc_info.owner, token_program);

    let mut data_slice = acc_info.data.as_slice();
    let state = TokenAccount::try_deserialize(&mut data_slice).expect("deserialize account");
    assert_eq!(state.owner, owner.pubkey());
    assert_eq!(state.mint, mint.pubkey());
    assert_eq!(state.amount, 0);
}

#[test]
fn mints_tokens() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    let owner = Keypair::new();
    
    create_token(&mut svm, &payer, &authority, &mint, token_program);
    let token_account = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint.pubkey(), token_program);

    let amount_to_mint = 1_000_000;
    mint_tokens(&mut svm, &payer, &authority, &mint.pubkey(), &token_account, token_program, amount_to_mint).unwrap();

    let acc_info = svm.get_account(&token_account).unwrap();
    let mut data_slice = acc_info.data.as_slice();
    let state = TokenAccount::try_deserialize(&mut data_slice).unwrap();
    assert_eq!(state.amount, amount_to_mint);

    let mint_info = svm.get_account(&mint.pubkey()).unwrap();
    let mut mint_data_slice = mint_info.data.as_slice();
    let mint_state = Mint::try_deserialize(&mut mint_data_slice).unwrap();
    assert_eq!(mint_state.supply, amount_to_mint);
}

#[test]
fn transfers_tokens() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    
    let source_owner = Keypair::new();
    let dest_owner = Keypair::new();
    
    create_token(&mut svm, &payer, &authority, &mint, token_program);
    let source_account = create_token_account(&mut svm, &payer, &source_owner.pubkey(), &mint.pubkey(), token_program);
    let dest_account = create_token_account(&mut svm, &payer, &dest_owner.pubkey(), &mint.pubkey(), token_program);

    let amount_to_mint = 1_000_000;
    mint_tokens(&mut svm, &payer, &authority, &mint.pubkey(), &source_account, token_program, amount_to_mint).unwrap();

    let transfer_amount = 400_000;
    transfer_tokens(&mut svm, &payer, &source_owner, &mint.pubkey(), &source_account, &dest_account, token_program, transfer_amount).unwrap();

    let source_info = svm.get_account(&source_account).unwrap();
    let mut source_data = source_info.data.as_slice();
    let source_state = TokenAccount::try_deserialize(&mut source_data).unwrap();
    assert_eq!(source_state.amount, amount_to_mint - transfer_amount);

    let dest_info = svm.get_account(&dest_account).unwrap();
    let mut dest_data = dest_info.data.as_slice();
    let dest_state = TokenAccount::try_deserialize(&mut dest_data).unwrap();
    assert_eq!(dest_state.amount, transfer_amount);

    let mint_info = svm.get_account(&mint.pubkey()).unwrap();
    let mut mint_data_slice = mint_info.data.as_slice();
    let mint_state = Mint::try_deserialize(&mut mint_data_slice).unwrap();
    assert_eq!(mint_state.supply, amount_to_mint);
}

#[test]
fn fails_to_mint_zero_amount() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    let owner = Keypair::new();

    create_token(&mut svm, &payer, &authority, &mint, token_program);
    let token_account = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint.pubkey(), token_program);
    mint_tokens(&mut svm, &payer, &authority, &mint.pubkey(), &token_account, token_program, 1000).unwrap();

    assert_rejected(&mut svm, &[token_account], &[mint.pubkey()], TokenStarterError::AmountMustBePositive.into(), |svm| {
        mint_tokens(svm, &payer, &authority, &mint.pubkey(), &token_account, token_program, 0)
    });
}

#[test]
fn fails_to_transfer_zero_amount() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    let owner = Keypair::new();

    create_token(&mut svm, &payer, &authority, &mint, token_program);
    let token_account = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint.pubkey(), token_program);
    let dest_owner = Keypair::new();
    let dest_account = create_token_account(&mut svm, &payer, &dest_owner.pubkey(), &mint.pubkey(), token_program);
    mint_tokens(&mut svm, &payer, &authority, &mint.pubkey(), &token_account, token_program, 1000).unwrap();

    assert_rejected(&mut svm, &[token_account, dest_account], &[mint.pubkey()], TokenStarterError::AmountMustBePositive.into(), |svm| {
        transfer_tokens(svm, &payer, &owner, &mint.pubkey(), &token_account, &dest_account, token_program, 0)
    });
}

#[test]
fn fails_to_mint_with_wrong_authority() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    let owner = Keypair::new();

    create_token(&mut svm, &payer, &authority, &mint, token_program);
    let token_account = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint.pubkey(), token_program);
    mint_tokens(&mut svm, &payer, &authority, &mint.pubkey(), &token_account, token_program, 1000).unwrap();
    let wrong_authority = Keypair::new();

    assert_rejected(&mut svm, &[token_account], &[mint.pubkey()], ErrorCode::ConstraintMintMintAuthority.into(), |svm| {
        mint_tokens(svm, &payer, &wrong_authority, &mint.pubkey(), &token_account, token_program, 100)
    });
}

#[test]
fn fails_to_transfer_with_wrong_authority() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    let owner = Keypair::new();

    create_token(&mut svm, &payer, &authority, &mint, token_program);
    let token_account = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint.pubkey(), token_program);
    let dest_owner = Keypair::new();
    let dest_account = create_token_account(&mut svm, &payer, &dest_owner.pubkey(), &mint.pubkey(), token_program);
    mint_tokens(&mut svm, &payer, &authority, &mint.pubkey(), &token_account, token_program, 1000).unwrap();
    let wrong_authority = Keypair::new();

    assert_rejected(&mut svm, &[token_account, dest_account], &[mint.pubkey()], ErrorCode::ConstraintTokenOwner.into(), |svm| {
        transfer_tokens(svm, &payer, &wrong_authority, &mint.pubkey(), &token_account, &dest_account, token_program, 100)
    });
}

#[test]
fn fails_on_wrong_mint() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint1 = Keypair::new();
    let mint2 = Keypair::new();

    create_token(&mut svm, &payer, &authority, &mint1, token_program);
    create_token(&mut svm, &payer, &authority, &mint2, token_program);

    let owner = Keypair::new();
    let token_account1 = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint1.pubkey(), token_program);
    let token_account2 = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint2.pubkey(), token_program);

    mint_tokens(&mut svm, &payer, &authority, &mint1.pubkey(), &token_account1, token_program, 1000).unwrap();

    // token_account1 belongs to mint1, but the transfer names mint2.
    assert_rejected(
        &mut svm,
        &[token_account1, token_account2],
        &[mint1.pubkey(), mint2.pubkey()],
        ErrorCode::ConstraintTokenMint.into(),
        |svm| {
            transfer_tokens(svm, &payer, &owner, &mint2.pubkey(), &token_account1, &token_account2, token_program, 100)
        },
    );
}

#[test]
fn fails_on_same_source_destination() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    let owner = Keypair::new();

    create_token(&mut svm, &payer, &authority, &mint, token_program);
    let token_account = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint.pubkey(), token_program);
    mint_tokens(&mut svm, &payer, &authority, &mint.pubkey(), &token_account, token_program, 1000).unwrap();

    // Anchor rejects a duplicated mutable account before the program's own
    // SourceEqualsDestination constraint is evaluated.
    assert_rejected(
        &mut svm,
        &[token_account],
        &[mint.pubkey()],
        ErrorCode::ConstraintDuplicateMutableAccount.into(),
        |svm| {
            transfer_tokens(svm, &payer, &owner, &mint.pubkey(), &token_account, &token_account, token_program, 100)
        },
    );
}

fn burn_tokens(
    svm: &mut LiteSVM,
    payer: &Keypair,
    authority: &Keypair,
    mint: &Pubkey,
    source: &Pubkey,
    token_program: Pubkey,
    amount: u64,
) -> Result<(), TransactionError> {
    let accounts = solana_level_1_token_starter::accounts::BurnTokens {
        authority: authority.pubkey(),
        mint: *mint,
        source: *source,
        token_program,
    };
    
    let instruction = Instruction {
        program_id: solana_level_1_token_starter::ID,
        accounts: accounts
            .to_account_metas(None)
            .into_iter()
            .map(|meta| AccountMeta { pubkey: meta.pubkey, is_signer: meta.is_signer, is_writable: meta.is_writable })
            .collect(),
        data: solana_level_1_token_starter::instruction::BurnTokens { amount }.data(),
    };
    
    let blockhash = svm.latest_blockhash();
    let message = Message::new(&[instruction], Some(&payer.pubkey()));
    let transaction = Transaction::new(&[payer, authority], message, blockhash);
    svm.send_transaction(transaction)
        .map(|_| ())
        .map_err(|failed| failed.err)
}

#[test]
fn burns_tokens() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    let owner = Keypair::new();
    
    create_token(&mut svm, &payer, &authority, &mint, token_program);
    let token_account = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint.pubkey(), token_program);

    let amount_to_mint = 1_000_000;
    mint_tokens(&mut svm, &payer, &authority, &mint.pubkey(), &token_account, token_program, amount_to_mint).unwrap();

    let amount_to_burn = 300_000;
    burn_tokens(&mut svm, &payer, &owner, &mint.pubkey(), &token_account, token_program, amount_to_burn).unwrap();

    let acc_info = svm.get_account(&token_account).unwrap();
    let mut data_slice = acc_info.data.as_slice();
    let state = TokenAccount::try_deserialize(&mut data_slice).unwrap();
    assert_eq!(state.amount, amount_to_mint - amount_to_burn);

    let mint_info = svm.get_account(&mint.pubkey()).unwrap();
    let mut mint_data_slice = mint_info.data.as_slice();
    let mint_state = Mint::try_deserialize(&mut mint_data_slice).unwrap();
    assert_eq!(mint_state.supply, amount_to_mint - amount_to_burn);
}

#[test]
fn fails_to_burn_zero_amount() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    let owner = Keypair::new();

    create_token(&mut svm, &payer, &authority, &mint, token_program);
    let token_account = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint.pubkey(), token_program);
    mint_tokens(&mut svm, &payer, &authority, &mint.pubkey(), &token_account, token_program, 1000).unwrap();

    assert_rejected(&mut svm, &[token_account], &[mint.pubkey()], TokenStarterError::AmountMustBePositive.into(), |svm| {
        burn_tokens(svm, &payer, &owner, &mint.pubkey(), &token_account, token_program, 0)
    });
}

#[test]
fn fails_to_burn_with_wrong_authority() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    let owner = Keypair::new();

    create_token(&mut svm, &payer, &authority, &mint, token_program);
    let token_account = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint.pubkey(), token_program);
    mint_tokens(&mut svm, &payer, &authority, &mint.pubkey(), &token_account, token_program, 1000).unwrap();
    let wrong_authority = Keypair::new();

    assert_rejected(&mut svm, &[token_account], &[mint.pubkey()], ErrorCode::ConstraintTokenOwner.into(), |svm| {
        burn_tokens(svm, &payer, &wrong_authority, &mint.pubkey(), &token_account, token_program, 100)
    });
}

#[test]
fn fails_to_burn_with_wrong_mint() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint1 = Keypair::new();
    let mint2 = Keypair::new();
    let owner = Keypair::new();

    create_token(&mut svm, &payer, &authority, &mint1, token_program);
    create_token(&mut svm, &payer, &authority, &mint2, token_program);

    let token_account1 = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint1.pubkey(), token_program);
    mint_tokens(&mut svm, &payer, &authority, &mint1.pubkey(), &token_account1, token_program, 1000).unwrap();

    // token_account1 belongs to mint1, but the burn names mint2.
    assert_rejected(
        &mut svm,
        &[token_account1],
        &[mint1.pubkey(), mint2.pubkey()],
        ErrorCode::ConstraintTokenMint.into(),
        |svm| burn_tokens(svm, &payer, &owner, &mint2.pubkey(), &token_account1, token_program, 100),
    );
}

// SPL Token `TokenError::InsufficientFunds`, returned by the token program itself.
const INSUFFICIENT_FUNDS: u32 = 1;

#[test]
fn fails_to_burn_insufficient_balance() {
    let token_program = anchor_spl::token_2022::ID;
    let (mut svm, payer) = setup_svm();
    let authority = Keypair::new();
    let mint = Keypair::new();
    let owner = Keypair::new();

    create_token(&mut svm, &payer, &authority, &mint, token_program);
    let token_account = create_token_account(&mut svm, &payer, &owner.pubkey(), &mint.pubkey(), token_program);
    mint_tokens(&mut svm, &payer, &authority, &mint.pubkey(), &token_account, token_program, 100).unwrap();

    assert_rejected(&mut svm, &[token_account], &[mint.pubkey()], INSUFFICIENT_FUNDS, |svm| {
        burn_tokens(svm, &payer, &owner, &mint.pubkey(), &token_account, token_program, 101)
    });
}
