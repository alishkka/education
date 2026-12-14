use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::error::EscrowError;
use crate::state::{DealCounter, EscrowState, EscrowStatus, COUNTER_SEED, ESCROW_SEED, VAULT_SEED};

#[derive(Accounts)]
#[instruction(deal_id: u64, amount: u64)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub sender: Signer<'info>,

    /// CHECK: only the pubkey is stored; the receiver does not sign or need to exist yet.
    pub receiver: UncheckedAccount<'info>,

    #[account(mint::token_program = token_program)]
    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        seeds = [COUNTER_SEED, sender.key().as_ref()],
        bump = deal_counter.bump,
        constraint = deal_counter.next_deal_id == deal_id @ EscrowError::InvalidDealId,
    )]
    pub deal_counter: Account<'info, DealCounter>,

    #[account(
        init,
        payer = sender,
        space = EscrowState::INIT_SPACE,
        seeds = [ESCROW_SEED, sender.key().as_ref(), &deal_id.to_le_bytes()],
        bump
    )]
    pub escrow_state: Account<'info, EscrowState>,

    #[account(
        init,
        payer = sender,
        seeds = [VAULT_SEED, escrow_state.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = escrow_state,
        token::token_program = token_program,
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<Initialize>, deal_id: u64, amount: u64) -> Result<()> {
    require!(amount > 0, EscrowError::AmountMustBePositive);
    require_keys_neq!(
        ctx.accounts.sender.key(),
        ctx.accounts.receiver.key(),
        EscrowError::SameSenderAndReceiver
    );

    let counter = &mut ctx.accounts.deal_counter;
    counter.next_deal_id = deal_id
        .checked_add(1)
        .ok_or(EscrowError::DealIdOverflow)?;

    let escrow = &mut ctx.accounts.escrow_state;
    escrow.sender = ctx.accounts.sender.key();
    escrow.receiver = ctx.accounts.receiver.key();
    escrow.mint = ctx.accounts.mint.key();
    escrow.amount = amount;
    escrow.deal_id = deal_id;
    escrow.bump = ctx.bumps.escrow_state;
    escrow.status = EscrowStatus::Created;

    Ok(())
}
