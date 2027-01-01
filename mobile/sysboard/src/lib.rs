//! SysBoard for phones. The same letters, glass and springs as on the computer (crates gfx, ui and sysanim);
//! what is here is the arrangement: home screen, panels, lock, and the gestures that lead from one to the other.
pub mod acts;
pub mod apps;
#[cfg(target_os = "android")]
pub mod card;
pub mod charge; pub mod deck; pub mod deep;
pub mod face; pub mod fly;
pub mod hand;
pub mod home;
#[cfg(target_os = "android")]
pub mod droid;
pub mod host;
pub mod keys;
pub mod live;
pub mod me; pub mod mine;
pub mod miria;
pub mod quick;
pub mod real;
pub mod notes;
pub mod pages;
pub mod panel;
pub mod phone;
#[allow(dead_code)]
#[path = "../../../sysboard/src/places.rs"]
pub mod places;
pub mod pic;
pub mod setup;
pub mod shop; pub mod shot;
#[cfg(feature = "tls")]
#[path = "../../../phone/engine/src/tls.rs"]
mod tls;
pub mod widgets;
pub mod words;
pub use host::{Host, Note, Sys};
pub use phone::{Button, Phone, Touch};
