//! How much memory a [`Memory`] of many formulas takes (design 6.8).
//!
//! ```sh
//! cargo run --release -p katex-complete-memory --example ram -- [records]
//! ```
//!
//! The formulas are made up, about 100 bytes each, 50 to an origin. It prints
//! how much the process grew while the memory was filled: private bytes on
//! Windows, from PowerShell, and the resident set on Linux, from `/proc`. So
//! the figure has the allocator's overhead in it.

use std::hint::black_box;
use std::process::ExitCode;

use katex_complete_memory::{Memory, MemoryConfig};

/// The memory of this process in bytes, if the system says.
fn used() -> Option<u64> {
    if cfg!(windows) {
        let script = format!(
            "(Get-Process -Id {}).PrivateMemorySize64",
            std::process::id()
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .ok()?;
        String::from_utf8(out.stdout).ok()?.trim().parse().ok()
    } else {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
        let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
        Some(kib * 1024)
    }
}

fn main() -> ExitCode {
    let records = std::env::args()
        .nth(1)
        .and_then(|n| n.parse().ok())
        .unwrap_or(50_000);
    let Some(before) = used() else {
        eprintln!("cannot read the memory of this process");
        return ExitCode::FAILURE;
    };
    let mut memory = Memory::new(MemoryConfig::default());
    let mut bytes = 0;
    for (origin, first) in (0..records).step_by(50).enumerate() {
        let formulas: Vec<String> = (first..records.min(first + 50))
            .map(|i| {
                format!(
                    "\\frac{{\\partial L_{{{i}}}}}{{\\partial w}} = \
                     \\sum_{{j=1}}^{{n}} (y_j - \\hat{{y}}_j) x_{{ij}} + \\lambda w_{{{i}}}"
                )
            })
            .collect();
        bytes += formulas.iter().map(String::len).sum::<usize>();
        memory.set_origin(&origin.to_string(), formulas.iter().map(String::as_str));
    }
    let Some(after) = used() else {
        eprintln!("cannot read the memory of this process");
        return ExitCode::FAILURE;
    };
    let held = black_box(&memory).len();
    let grown = after.saturating_sub(before);
    println!("records {held}");
    println!("formula bytes {bytes}");
    println!("grown bytes {grown}");
    println!("grown bytes per record {}", grown / held.max(1) as u64);
    ExitCode::SUCCESS
}
