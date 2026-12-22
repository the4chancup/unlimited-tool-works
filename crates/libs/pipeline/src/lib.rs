//! The shared scaffolding every compiling tool (the Compiler, the Balls
//! compiler, the Stadium compiler) runs on: the run's memory budget and its cap
//! and cancellation, the rayon worker count, and the `CpkStem` every emitted
//! CPK name is validated against. Also the watch over a folder of exports, which
//! the tools that list one share. A browser has no folder to watch, so the web build has none.

mod budget;
mod cpk_stem;
#[cfg(not(target_arch = "wasm32"))]
mod folder_watch;
mod memory;
mod threads;

pub use budget::{Cancelled, MIN_FREE_BUDGET, MemoryBudget, Permit};
pub use cpk_stem::{CpkStem, CpkStemError};
#[cfg(not(target_arch = "wasm32"))]
pub use folder_watch::{FolderChange, FolderWatch, WatchError};
pub use memory::memory_cap;
pub use threads::thread_count_detect;
