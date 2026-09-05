use anchor_lang::prelude::*;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq)]
pub enum EscrowStatus {
    Created,
    Funded,
    Released,
    Cancelled,
}

#[account]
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
