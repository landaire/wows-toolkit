//! The armor viewer's panels beside and over the hull:
//!
//! - `ships`: the ships the Analysis tab fires, with the search that adds them.
//! - `pen`: the penetration checker, which reads the ships being compared against the plate under
//!   the pointer, and the incoming fire log of a ship opened from a replay.
//! - `trajectory`: what the next cast is fired with, a marker per cast arc and the editor of the
//!   arc a marker selects.
//! - `plate_detail`: the plates a shell struck and what it did to each, for a cast arc and for a
//!   shell picked in the incoming fire log.
//! - `export`: the GLB export dialog, and the export it confirms, run off the UI thread.
//! - `legend`: the armor thickness legend.
//! - `splash`: the zones a burst reached, and what each compared shell does to their plating.
//!
//! The tab owns one `PenetrationState` per pane and hands the panels the viewport's state.

pub mod export;
pub mod incoming;
pub mod legend;
pub mod pen;
mod plate_detail;
pub mod ships;
pub mod splash;
#[cfg(test)]
mod tests;
pub mod trajectory;
