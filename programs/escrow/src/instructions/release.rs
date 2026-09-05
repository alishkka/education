use anchor_lang::prelude::*;
use anchor_spl::token_interface::{self, Mint, TokenAccount, TokenInterface, TransferChecked, CloseAccount};

use crate::state::{EscrowState, EscrowStatus};
use crate::error::EscrowError;

#[derive(Accounts)]
pub struct Release<'info> {
    #[account(mut)]
    pub sender: Signer<'info>,
    
    #[account(
        mut,
        has_one = sender @ EscrowError::Unauthorized,
        has_one = receiver,
        has_one = mint @ EscrowError::MintMismatch,
        constraint = escrow_state.status == EscrowStatus::Funded @ EscrowError::InvalidStateTransition,
        close = sender
    )]
    pub escrow_state: Account<'info, EscrowState>,
    
    /// CHECK: This is safe because we only verify the pubkey matches `escrow_state.receiver`
    #[account(mut)]
    pub receiver: UncheckedAccount<'info>,
    
    #[account(
        mut,
        seeds = [b"vault", escrow_state.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = escrow_state,
        token::token_program = token_program,
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,
    
    #[account(
        mut,
        token::mint = mint,
        token::authority = receiver,
        token::token_program = token_program,
    )]
    pub receiver_token_account: InterfaceAccount<'info, TokenAccount>,
    
    pub mint: InterfaceAccount<'info, Mint>,
    
    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handler(ctx: Context<Release>) -> Result<()> {
    let escrow = &mut ctx.accounts.escrow_state;
    
    let signer_seeds: &[&[&[u8]]] = &[&[
        b"escrow",
        escrow.sender.as_ref(),
        &escrow.deal_id.to_le_bytes(),
        &[escrow.bump],
    ]];

    // 1. Transfer tokens from vault to receiver
    let cpi_transfer_accounts = TransferChecked {
        from: ctx.accounts.vault.to_account_info(),
        mint: ctx.accounts.mint.to_account_info(),
        to: ctx.accounts.receiver_token_account.to_account_info(),
        authority: escrow.to_account_info(),
    };
    
    let cpi_transfer_ctx = CpiContext::new_with_signer(
        ctx.accounts.token_program.to_account_info(),
        cpi_transfer_accounts,
        signer_seeds,
    );
    token_interface::transfer_checked(cpi_transfer_ctx, escrow.amount, ctx.accounts.mint.decimals)?;

    // 2. Close vault account and return rent to sender
    let cpi_close_accounts = CloseAccount {
        account: ctx.accounts.vault.to_account_info(),
        destination: ctx.accounts.sender.to_account_info(),
        authority: escrow.to_account_info(),
    };
    
    let cpi_close_ctx = CpiContext::new_with_signer(
        ctx.accounts.token_program.to_account_info(),
        cpi_close_accounts,
        signer_seeds,
    );
    token_interface::close_account(cpi_close_ctx)?;
    
    escrow.status = EscrowStatus::Released;
    
    Ok(())
}
