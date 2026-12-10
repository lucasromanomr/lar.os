/// Where an installed app came from. Decides how it can be updated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppSource {
    /// Installed from a store; `store_id` is the app's id in that catalog.
    Store { store_id: String },
    /// A Compose file the user wrote or pasted.
    Custom,
    /// Adopted from another system during a migration (`from` names it, e.g. `homeio`).
    Imported { from: String },
}
