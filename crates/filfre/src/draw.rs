//! Asking the model for one picture.
//!
//! [`Drawing`] is everything one request needs (prompt, reference images,
//! aspect ratio, seed); [`draw`] sends it through any [`lm::Backend`] and
//! returns the first image. `generate` and `fill` both go through here, so a
//! later mode that feeds earlier renders back in as references (see
//! `gnusto-a07e`) only changes what it puts in [`Drawing::references`].

use std::env;

use image::RgbImage;
use lm::{Backend, Format, Gemini, Message, Part, Request};

use crate::imaging::png_bytes;

/// The Gemini model that draws (Nano Banana Pro), as in Python's `filfre`.
pub const NANOBANANA_MODEL_ID: &str = "gemini-3-pro-image-preview";

/// One image to draw.
#[derive(Clone, Copy, Debug)]
pub struct Drawing<'a> {
    /// What to draw.
    pub prompt: &'a str,
    /// Images the model should match in look and composition (may be empty).
    pub references: &'a [RgbImage],
    /// The service's aspect-ratio string, such as `"1:1"` or `"2:1"`.
    pub aspect_ratio: &'a str,
    /// A reproducibility hint, given to the model in the prompt when there are
    /// references (the API has no seed of its own here).
    pub seed: i64,
}

/// The request for a [`Drawing`]: the prompt text, then each reference image
/// as a PNG part. With references the text asks for visual consistency and
/// carries the seed; without, it is the prompt alone.
///
/// # Errors
/// If a reference image cannot be encoded.
pub fn request(drawing: &Drawing<'_>) -> Result<Request, String> {
    let text = if drawing.references.is_empty() {
        drawing.prompt.to_owned()
    } else {
        format!(
            "Generate an image based on the following description, using the \
             provided reference images for visual consistency and composition. \
             Seed: {}.\n\n{}",
            drawing.seed, drawing.prompt
        )
    };
    let mut parts = vec![Part::text(text)];
    for reference in drawing.references {
        parts.push(Part::png(&png_bytes(reference)?));
    }
    Ok(Request {
        messages: vec![Message::user(parts)],
        format: Format::Image {
            aspect_ratio: Some(drawing.aspect_ratio.to_owned()),
        },
        ..Request::default()
    })
}

/// Draws `drawing` and returns the first image the model sent back.
///
/// # Errors
/// The model service's error, or a message if no image came back.
pub fn draw(backend: &dyn Backend, drawing: &Drawing<'_>) -> Result<lm::Image, String> {
    let response = backend
        .complete(&request(drawing)?)
        .map_err(|e| e.to_string())?;
    response.images.into_iter().next().ok_or_else(|| {
        format!(
            "{} returned no image. Response: {}",
            response.model, response.text
        )
    })
}

/// The Gemini backend from the environment: `GOOGLE_API_KEY`, else
/// `GEMINI_API_KEY` (the order Google's Python SDK uses).
///
/// # Errors
/// A message naming the variables when neither is set.
pub fn gemini_from_env() -> Result<Box<dyn Backend>, String> {
    let key = ["GOOGLE_API_KEY", "GEMINI_API_KEY"]
        .iter()
        .find_map(|name| env::var(name).ok().filter(|v| !v.is_empty()))
        .ok_or("no API key: set GEMINI_API_KEY (or GOOGLE_API_KEY)")?;
    let mut gemini = Gemini::new(NANOBANANA_MODEL_ID, key);
    // The pro image model can take a minute or more per picture.
    gemini.timeout = std::time::Duration::from_secs(300);
    Ok(Box::new(gemini))
}
