//! ZIL reader and ZIL-to-Grue converter: the Rust port of `src/zil/` and
//! `src/grue/converter.py` (the `zilch` tool).
//!
//! ```
//! use zilch::{convert_zil_to_grue, extract_game_data, parse};
//!
//! let ast = parse("<ROOM KITCHEN (IN ROOMS) (DESC \"A kitchen\")>", "<string>").unwrap();
//! let data = extract_game_data(&ast);
//! let out = convert_zil_to_grue(&data, "Demo", "", None);
//! assert!(out.grue_source.contains("(room @kitchen"));
//! ```
//!
//! Pipeline: [`tokenize`]/[`parse`] (text to [`Node`]s), [`extract_game_data`]
//! (nodes to [`GameData`]), [`load_game`] (files and `INSERT-FILE` includes
//! to [`GameData`]), then [`convert_zil_to_grue`] ([`GameData`] to Grue text).
//! The converter writes text directly, byte for byte what Python wrote (bar
//! the documented differences in [`converter`]), rather than building Grue
//! syntax trees.

pub mod ast;
pub mod converter;
pub mod error;
pub mod extractor;
pub mod loader;
pub mod parser;
pub mod pyfmt;
pub mod tokenizer;

pub use ast::{Node, Pos};
pub use converter::{ConversionResult, Stats, ast_to_zil, convert_zil_to_grue, routine_to_zil};
pub use error::ZilError;
pub use extractor::{
    Constant, GameData, Global, Property, Routine, Syntax, Value, ZilObject, extract_game_data,
};
pub use loader::{load_game, parse_directory, parse_file, parse_with_includes};
pub use parser::{Parser, parse};
pub use tokenizer::{Token, TokenType, Tokenizer, tokenize};
