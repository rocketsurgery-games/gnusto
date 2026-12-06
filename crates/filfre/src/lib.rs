//! The `filfre` command: illustrations for Grue games. See `docs/filfre.md`.
//!
//! * `brief` and `fill --dry-run` print exactly what Python's `filfre` prints
//!   (the manifest, briefs, styles and asset lookup are `grue-analysis`'s;
//!   this crate parses arguments, loads the game and sets the exit status).
//! * `generate` and `fill` draw through an [`lm::Backend`] (Gemini image
//!   output) and use the `image` crate for the little image work there is:
//!   EXIF orientation, RGB, resize and JPEG at quality 90.
//!
//! [`draw`] is the one place a request to the model is built, [`imaging`] the
//! one place pixels are touched, and [`cli`] takes the backend as an argument
//! so tests replay recorded exchanges instead of calling out.

pub mod cli;
pub mod draw;
pub mod imaging;
pub mod load;
