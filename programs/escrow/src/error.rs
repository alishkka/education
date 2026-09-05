use anchor_lang::prelude::*;

#[error_code]
pub enum EscrowError {
    #[msg("Amount must be greater than zero")]
    AmountMustBePositive,
    #[msg("Invalid state transition")]
    InvalidStateTransition,
    #[msg("Unauthorized access")]
    Unauthorized,
    #[msg("Mint mismatch")]
    MintMismatch,
    #[msg("Sender and receiver cannot be the same")]
    SameSenderAndReceiver,
}
