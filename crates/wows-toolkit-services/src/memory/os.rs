//! What the operating system reports of the machine's memory.
//!
//! "Available" is what an allocation can still draw on: on Windows the commit charge left before
//! the commit limit (physical memory plus the page file), which is where an allocation is
//! refused; on Linux `MemAvailable`. Other platforms report nothing.

use super::ByteCount;

/// Reads the available memory. Holds what a reading needs between polls, so a poll allocates
/// nothing.
pub(super) struct AvailableReader {
    #[cfg(target_os = "linux")]
    text: String,
}

impl AvailableReader {
    pub(super) fn new() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            text: String::with_capacity(4096),
        }
    }

    pub(super) fn read(&mut self) -> Option<ByteCount> {
        #[cfg(target_os = "linux")]
        {
            read_meminfo(&mut self.text)?;
            meminfo_field(&self.text, "MemAvailable:")
        }
        #[cfg(windows)]
        {
            windows::status().map(|status| ByteCount::new(status.ullAvailPageFile))
        }
        #[cfg(not(any(target_os = "linux", windows)))]
        {
            None
        }
    }
}

/// The machine's physical memory.
pub(super) fn total_physical() -> Option<ByteCount> {
    #[cfg(target_os = "linux")]
    {
        let mut text = String::new();
        read_meminfo(&mut text)?;
        meminfo_field(&text, "MemTotal:")
    }
    #[cfg(windows)]
    {
        windows::status().map(|status| ByteCount::new(status.ullTotalPhys))
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        None
    }
}

#[cfg(target_os = "linux")]
fn read_meminfo(text: &mut String) -> Option<()> {
    use std::io::Read as _;

    text.clear();
    std::fs::File::open("/proc/meminfo").and_then(|mut file| file.read_to_string(text)).ok()?;
    Some(())
}

/// The value of `field` in `/proc/meminfo` text, which gives it in KiB.
#[cfg(any(target_os = "linux", test))]
fn meminfo_field(text: &str, field: &str) -> Option<ByteCount> {
    let line = text.lines().find_map(|line| line.strip_prefix(field))?;
    let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(ByteCount::new(kib.checked_mul(1024)?))
}

#[cfg(windows)]
mod windows {
    use windows_sys::Win32::System::SystemInformation::GlobalMemoryStatusEx;
    use windows_sys::Win32::System::SystemInformation::MEMORYSTATUSEX;

    pub(super) fn status() -> Option<MEMORYSTATUSEX> {
        // SAFETY: MEMORYSTATUSEX is plain data, for which all zeroes is a valid value.
        let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        // SAFETY: `status` is a valid MEMORYSTATUSEX with its length set.
        let succeeded = unsafe { GlobalMemoryStatusEx(&mut status) };
        (succeeded != 0).then_some(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meminfo_fields_are_read_in_kibibytes() {
        let text = "MemTotal:       32617488 kB\nMemFree:         1180428 kB\nMemAvailable:   20135116 kB\n";
        assert_eq!(meminfo_field(text, "MemTotal:"), Some(ByteCount::new(32_617_488 * 1024)));
        assert_eq!(meminfo_field(text, "MemAvailable:"), Some(ByteCount::new(20_135_116 * 1024)));
        assert_eq!(meminfo_field(text, "SwapTotal:"), None);
    }
}
