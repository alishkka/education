use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    self, CloseAccount, Mint, TokenAccount, TokenInterface, TransferChecked,
};

use crate::error::EscrowError;
use crate::state::{EscrowState, EscrowStatus, ESCROW_SEED, VAULT_SEED};

#[derive(Accounts)]
pub struct Release<'info> {
    #[account(mut)]
    pub sender: Signer<'info>,

    #[account(
        mut,
        has_one = sender @ EscrowError::Unauthorized,
        has_one = receiver @ EscrowError::ReceiverMismatch,
        has_one = mint @ EscrowError::MintMismatch,
        constraint = escrow_state.status == EscrowStatus::Funded @ EscrowError::InvalidStateTransition,
        close = sender
    )]
    pub escrow_state: Account<'info, EscrowState>,

    /// CHECK: only compared with `escrow_state.receiver` via `has_one`.
    pub receiver: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [VAULT_SEED, escrow_state.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = escrow_state,
        token::token_program = token_program,
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    // Only the receiver's canonical ATA is accepted, not any account the receiver owns.
    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = receiver,
        associated_token::token_program = token_program,
    )]
    pub receiver_token_account: InterfaceAccount<'info, TokenAccount>,

    pub mint: InterfaceAccount<'info, Mint>,

    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handler(ctx: Context<Release>) -> Result<()> {
    let escrow = &ctx.accounts.escrow_state;
    // Anyone can transfer extra tokens into the vault. Sweeping the whole
    // balance keeps `close_account` from failing and locking the deal.
    let vault_balance = ctx.accounts.vault.amount;
    require_gte!(vault_balance, escrow.amount, EscrowError::VaultUnderfunded);

    let sender_key = escrow.sender;
    let deal_id_bytes = escrow.deal_id.to_le_bytes();
    let bump = [escrow.bump];
    let signer_seeds: &[&[&[u8]]] = &[&[ESCROW_SEED, sender_key.as_ref(), &deal_id_bytes, &bump]];

    let transfer_accounts = TransferChecked {
        from: ctx.accounts.vault.to_account_info(),
        mint: ctx.accounts.mint.to_account_info(),
        to: ctx.accounts.receiver_token_account.to_account_info(),
        authority: ctx.accounts.escrow_state.to_account_info(),
    };
    let transfer_ctx = CpiContext::new_with_signer(
        ctx.accounts.token_program.key(),
        transfer_accounts,
        signer_seeds,
    );
    token_interface::transfer_checked(transfer_ctx, vault_balance, ctx.accounts.mint.decimals)?;

    let close_accounts = CloseAccount {
        account: ctx.accounts.vault.to_account_info(),
        destination: ctx.accounts.sender.to_account_info(),
        authority: ctx.accounts.escrow_state.to_account_info(),
    };
    let close_ctx = CpiContext::new_with_signer(
        ctx.accounts.token_program.key(),
        close_accounts,
        signer_seeds,
    );
    token_interface::close_account(close_ctx)?;

    // Terminal state; Anchor then closes `escrow_state` (`close = sender`).
    ctx.accounts.escrow_state.status = EscrowStatus::Released;
    Ok(())
}
