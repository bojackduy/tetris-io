/// Jstris `startReadyGo`: READY, then GO after 900 ms, play after 1800 ms.
pub const READY_GO_MS: u64 = 1800;
pub const GO_AT_MS: u64 = 900;

pub fn clamp_dt_ms(dt_ms: u64, max_ms: u64) -> u64 {
    if dt_ms > max_ms { max_ms } else { dt_ms }
}
