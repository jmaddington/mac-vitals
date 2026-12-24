//! The two readings macmon does not have: how many cores macOS will use, and its heat level.

use std::ffi::CString;
use std::os::raw::{c_char, c_int};

unsafe extern "C" {
    fn notify_register_check(name: *const c_char, out_token: *mut c_int) -> u32;
    fn notify_get_state(token: c_int, state: *mut u64) -> u32;
}

/// Reads an integer sysctl of 4 or 8 bytes. None if it does not exist.
fn sysctl_u64(name: &str) -> Option<u64> {
    let name = CString::new(name).ok()?;
    let mut value: u64 = 0;
    let mut size = size_of::<u64>();
    // Little endian, so a 4 byte value lands in the low half of the zeroed u64.
    let rc = unsafe {
        libc::sysctlbyname(name.as_ptr(), (&raw mut value).cast(), &mut size, std::ptr::null_mut(), 0)
    };
    (rc == 0).then_some(value)
}

/// Core counts: every core, and the slow (efficiency) ones.
#[derive(Clone, Copy, Debug)]
pub struct Cores {
    pub total: u32,
    pub slow: u32,
}

impl Cores {
    pub fn detect() -> Option<Self> {
        Some(Self {
            total: sysctl_u64("hw.logicalcpu")? as u32,
            slow: sysctl_u64("hw.perflevel1.logicalcpu").unwrap_or(0) as u32,
        })
    }

    /// Splits the scheduler's bitmask into (all allowed cores, allowed fast cores).
    // AIDEV-NOTE: assumes slow cores have the lowest ids. True on M4 Max (ioreg cluster-type); recheck on a new chip.
    pub fn count(&self, mask: u64) -> (u32, u32) {
        // -1, every bit set, means "all of them", so drop bits past the last real core.
        let mask = mask & 1u64.checked_shl(self.total).map_or(u64::MAX, |bit| bit - 1);
        (mask.count_ones(), (mask >> self.slow).count_ones())
    }
}

/// Bitmask of the cores the scheduler is willing to use right now.
pub fn allowed_core_mask() -> Option<u64> {
    sysctl_u64("kern.sched_recommended_cores")
}

/// macOS's own heat level: 0 normal, 1 moderate, 2 heavy, 3 trapping, 4 sleeping.
pub struct HeatLevel(c_int);

impl HeatLevel {
    pub fn new() -> Option<Self> {
        let mut token = 0;
        let rc = unsafe {
            notify_register_check(c"com.apple.system.thermalpressurelevel".as_ptr(), &mut token)
        };
        (rc == 0).then_some(Self(token))
    }

    pub fn read(&self) -> Option<u64> {
        let mut state = 0;
        (unsafe { notify_get_state(self.0, &mut state) } == 0).then_some(state)
    }
}

pub fn heat_name(level: Option<u64>) -> &'static str {
    match level {
        Some(0) => "normal",
        Some(1) => "moderate",
        Some(2) => "heavy",
        Some(3) => "critical",
        Some(4) => "forcing sleep",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_masks_seen_on_2026_12_23() {
        let m4_max = Cores { total: 16, slow: 4 };
        assert_eq!(m4_max.count(3135), (8, 4));
        assert_eq!(m4_max.count(1055), (6, 2));
        assert_eq!(m4_max.count(15), (4, 0));
        assert_eq!(m4_max.count(65535), (16, 12));
    }

    #[test]
    fn minus_one_means_every_core() {
        // What a virtual Mac on macOS 26 reports.
        assert_eq!(Cores { total: 3, slow: 0 }.count(u64::MAX), (3, 3));
        assert_eq!(Cores { total: 16, slow: 4 }.count(u64::MAX), (16, 12));
    }

    #[test]
    fn a_missing_sysctl_is_none_not_zero() {
        assert_eq!(sysctl_u64("kern.no_such_thing"), None);
    }

    #[test]
    fn reads_this_mac() {
        let cores = Cores::detect().unwrap();
        let (all, fast) = cores.count(allowed_core_mask().unwrap());
        assert!(all >= 1 && all <= cores.total && fast <= all, "{all} allowed, {fast} fast, {cores:?}");
        assert!(HeatLevel::new().unwrap().read().unwrap() <= 4);
    }
}
