//! SysBoard for phones. The same letters, glass and springs as on the computer (crates gfx, ui and sysanim);
//! what is here is the arrangement: home screen, panels, lock, and the gestures that lead from one to the other.
pub mod acts;
pub mod apps;
pub mod charge;
pub mod home;
#[cfg(target_os = "android")]
pub mod droid;
pub mod host;
pub mod live;
pub mod real;
pub mod notes;
pub mod pages;
pub mod panel;
pub mod phone;
pub mod pic;
pub mod widgets;
pub use host::{Host, Note, Sys};
pub use phone::{Button, Phone, Touch};
