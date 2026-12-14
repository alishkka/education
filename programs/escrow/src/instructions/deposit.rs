use anchor_lang::prelude::*;
use anchor_spl::token_interface::{self, Mint, TokenAccount, TokenInterface, TransferChecked};

use crate::error::EscrowError;
use crate::state::{EscrowState, EscrowStatus, VAULT_SEED};

#[derive(Accounts)]
pub struct Deposit<'info> {
    pub sender: Signer<'info>,

    #[account(
        mut,
        has_one = sender @ EscrowError::Unauthorized,
        has_one = mint @ EscrowError::MintMismatch,
        constraint = escrow_state.status == EscrowStatus::Created @ EscrowError::InvalidStateTransition,
    )]
    pub escrow_state: Account<'info, EscrowState>,

    #[account(
        mut,
        seeds = [VAULT_SEED, escrow_state.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = escrow_state,
        token::token_program = token_program,
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        token::mint = mint,
        token::authority = sender,
        token::token_program = token_program,
    )]
    pub sender_token_account: InterfaceAccount<'info, TokenAccount>,

    pub mint: InterfaceAccount<'info, Mint>,

    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handler(ctx: Context<Deposit>) -> Result<()> {
    let amount = ctx.accounts.escrow_state.amount;
    let vault_before = ctx.accounts.vault.amount;

    let cpi_accounts = TransferChecked {
        from: ctx.accounts.sender_token_account.to_account_info(),
        mint: ctx.accounts.mint.to_account_info(),
        to: ctx.accounts.vault.to_account_info(),
        authority: ctx.accounts.sender.to_account_info(),
    };
    let cpi_context = CpiContext::new(ctx.accounts.token_program.key(), cpi_accounts);
    token_interface::transfer_checked(cpi_context, amount, ctx.accounts.mint.decimals)?;

    // A Token-2022 transfer fee would leave the vault short of `amount`.
    ctx.accounts.vault.reload()?;
    let received = ctx
        .accounts
        .vault
        .amount
        .checked_sub(vault_before)
        .ok_or(EscrowError::UnexpectedDepositAmount)?;
    require_eq!(received, amount, EscrowError::UnexpectedDepositAmount);

    ctx.accounts.escrow_state.status = EscrowStatus::Funded;
    Ok(())
}
