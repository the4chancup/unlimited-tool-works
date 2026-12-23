//! The shared scaffolding every compiling tool (the Compiler, the Balls
//! compiler, the Stadium compiler) runs on: the run's memory budget and its cap
//! and cancellation, the rayon worker count, and the `CpkStem` every emitted
//! CPK name is validated against. Also the watch over a folder of exports, which
//! the tools that list one share, the copy of an export into it, and the retry of a step on
//! a folder another process holds for a moment. A browser has no folder of exports, so the
//! web build has none of them.

mod budget;
#[cfg(not(target_arch = "wasm32"))]
mod copy_in;
mod cpk_stem;
#[cfg(not(target_arch = "wasm32"))]
mod folder_watch;
#[cfg(not(target_arch = "wasm32"))]
mod locked;
mod memory;
mod threads;

pub use budget::{Cancelled, MIN_FREE_BUDGET, MemoryBudget, Permit};
#[cfg(not(target_arch = "wasm32"))]
pub use copy_in::{COPYING, CopyInError, copy_in, copy_tree};
pub use cpk_stem::{CpkStem, CpkStemError};
#[cfg(not(target_arch = "wasm32"))]
pub use folder_watch::{FolderChange, FolderWatch, WatchError};
#[cfg(not(target_arch = "wasm32"))]
pub use locked::retry_while_locked;
pub use memory::memory_cap;
pub use threads::thread_count_detect;
