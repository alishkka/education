use anchor_lang::prelude::*;

use crate::state::{DealCounter, COUNTER_SEED};

#[derive(Accounts)]
pub struct InitDealCounter<'info> {
    #[account(mut)]
    pub sender: Signer<'info>,

    // Plain `init`: a second call fails, so the counter can never be reset.
    #[account(
        init,
        payer = sender,
        space = DealCounter::INIT_SPACE,
        seeds = [COUNTER_SEED, sender.key().as_ref()],
        bump
    )]
    pub deal_counter: Account<'info, DealCounter>,

    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<InitDealCounter>) -> Result<()> {
    let counter = &mut ctx.accounts.deal_counter;
    counter.next_deal_id = 0;
    counter.bump = ctx.bumps.deal_counter;
    Ok(())
}
