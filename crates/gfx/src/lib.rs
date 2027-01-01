//! Everything that is seen on the screen of astraOS is drawn here: only what
//! has changed, blur included. By the graphics card where there is a driver
//! for it (`gl`), else by the processor, on all its cores (`render`).
pub mod art;
pub mod assets;
pub mod geom;
pub mod gl;
pub mod edit;
pub mod image;
pub mod list;
pub mod plate;
pub mod path;
pub mod pixels;
pub mod pool;
pub mod render;
pub mod shape;
pub mod shelf;
pub mod symbol;
pub mod tall;
pub mod text;
pub use geom::*;
pub use image::Image;
pub use list::{List, Look, Paint, Pour, Rec, Wave};
pub use path::{Path, Seg, Xf};
pub use render::Renderer;
pub use text::{signs_of, clock_face, rich, text, Align, Lay, Letters, Part, Style, Text, CLOCKS};
