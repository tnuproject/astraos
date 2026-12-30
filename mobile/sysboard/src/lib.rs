//! SysBoard for phones. The same letters, glass and springs as on the computer (crates gfx, ui and sysanim);
//! what is here is the arrangement: home screen, panels, lock, and the gestures that lead from one to the other.
pub mod acts;
pub mod apps;
pub mod home;
pub mod host;
pub mod notes;
pub mod panel;
pub mod phone;
pub mod pic;
pub use host::{Host, Note, Sys};
pub use phone::{Button, Phone, Touch};
