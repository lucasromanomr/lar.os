use super::InterfaceName;

/// Which link should carry the default route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrimaryLink {
    /// Leave route metrics as the connection profiles define them.
    Automatic,
    /// Give this interface the lowest metric.
    Interface(InterfaceName),
}
