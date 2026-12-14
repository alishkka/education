use anchor_lang::prelude::*;

pub const ESCROW_SEED: &[u8] = b"escrow";
pub const VAULT_SEED: &[u8] = b"vault";
pub const COUNTER_SEED: &[u8] = b"counter";

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscrowStatus {
    Created,
    Funded,
    Released,
    Cancelled,
}

#[account]
#[derive(Debug)]
pub struct EscrowState {
    pub sender: Pubkey,
    pub receiver: Pubkey,
    pub mint: Pubkey,
    pub amount: u64,
    pub deal_id: u64,
    pub bump: u8,
    pub status: EscrowStatus,
}

impl EscrowState {
    pub const INIT_SPACE: usize = 8 // discriminator
        + 32 // sender
        + 32 // receiver
        + 32 // mint
        + 8  // amount
        + 8  // deal_id
        + 1  // bump
        + 1; // status (enum)
}

/// Per-sender monotonic counter. It is never closed, so a `deal_id` that was
/// used once can never be opened again, even after its `EscrowState` is closed.
#[account]
#[derive(Debug)]
pub struct DealCounter {
    pub next_deal_id: u64,
    pub bump: u8,
}

impl DealCounter {
    pub const INIT_SPACE: usize = 8 // discriminator
        + 8  // next_deal_id
        + 1; // bump
}
