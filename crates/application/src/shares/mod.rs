//! Use cases of the shares feature. Every change goes through the
//! [`SharesCoordinator`], which serialises "check, save, render, validate,
//! install, reload" so concurrent requests can never leave Samba's file out
//! of step with the database.

mod check_users;
mod coordinator;
mod create_share;
mod delete_share;
mod get_time_machine;
mod list_shares;
mod set_smb_password;
mod set_time_machine;
mod set_up_samba;
mod sync_shares;
mod update_share;

#[cfg(test)]
pub(crate) mod fakes;

pub use coordinator::SharesCoordinator;
pub use create_share::CreateShare;
pub use delete_share::DeleteShare;
pub use get_time_machine::GetTimeMachine;
pub use list_shares::{ListShares, SharesOverview};
pub use set_smb_password::SetSmbPassword;
pub use set_time_machine::SetTimeMachine;
pub use set_up_samba::SetUpSamba;
pub use sync_shares::SyncShares;
pub use update_share::UpdateShare;
