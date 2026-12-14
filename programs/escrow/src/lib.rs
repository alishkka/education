use anchor_lang::prelude::*;

pub mod error;
pub mod instructions;
pub mod state;

pub use instructions::*;
pub use state::*;

declare_id!("Escrow1111111111111111111111111111111111111");

#[program]
pub mod escrow {
    use super::*;

    pub fn init_deal_counter(ctx: Context<InitDealCounter>) -> Result<()> {
        instructions::init_deal_counter::handler(ctx)
    }

    pub fn initialize(ctx: Context<Initialize>, deal_id: u64, amount: u64) -> Result<()> {
        instructions::initialize::handler(ctx, deal_id, amount)
    }

    pub fn deposit(ctx: Context<Deposit>) -> Result<()> {
        instructions::deposit::handler(ctx)
    }

    pub fn release(ctx: Context<Release>) -> Result<()> {
        instructions::release::handler(ctx)
    }

    pub fn cancel(ctx: Context<Cancel>) -> Result<()> {
        instructions::cancel::handler(ctx)
    }
}
