use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::state::{EscrowState, EscrowStatus};
use crate::error::EscrowError;

#[derive(Accounts)]
#[instruction(deal_id: u64, amount: u64)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub sender: Signer<'info>,
    
    /// CHECK: We just need the receiver's pubkey, they don't need to sign or exist yet
    pub receiver: UncheckedAccount<'info>,
    
    #[account(mint::token_program = token_program)]
    pub mint: InterfaceAccount<'info, Mint>,
    
    #[account(
        init,
        payer = sender,
        space = EscrowState::INIT_SPACE,
        seeds = [b"escrow", sender.key().as_ref(), &deal_id.to_le_bytes()],
        bump
    )]
    pub escrow_state: Account<'info, EscrowState>,
    
    #[account(
        init,
        payer = sender,
        seeds = [b"vault", escrow_state.key().as_ref()],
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
    require!(ctx.accounts.sender.key() != ctx.accounts.receiver.key(), EscrowError::SameSenderAndReceiver);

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
