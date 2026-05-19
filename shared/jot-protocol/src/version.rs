/// Wire-protocol version. Bump MAJOR on breaking changes, MINOR on
/// additive changes. Servers include this in error responses so clients
/// can detect drift.
pub const PROTOCOL_VERSION: &str = "1.0";
