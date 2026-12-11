//! Use cases of passkeys: adding and removing them in Account, and signing in with one.

mod begin_registration;
mod begin_sign_in;
mod ceremonies;
mod finish_registration;
mod list_passkeys;
mod sign_in;

#[cfg(test)]
mod fakes;

pub use begin_registration::{BeginRegistration, RegistrationOptions};
pub use begin_sign_in::{BeginPasskeySignIn, SignInOptions};
pub use ceremonies::Ceremonies;
pub use finish_registration::FinishRegistration;
pub use list_passkeys::{DeletePasskey, ListPasskeys};
pub use sign_in::{PasskeyAssertion, PasskeySignIn};
