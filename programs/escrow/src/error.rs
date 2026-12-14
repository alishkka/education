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
    #[msg("Receiver does not match the escrow")]
    ReceiverMismatch,
    #[msg("deal_id must equal the sender's next unused deal id")]
    InvalidDealId,
    #[msg("Deal id counter overflow")]
    DealIdOverflow,
    #[msg("Vault did not receive exactly the escrow amount (transfer fee mints are not supported)")]
    UnexpectedDepositAmount,
    #[msg("Vault holds less than the escrow amount")]
    VaultUnderfunded,
}
