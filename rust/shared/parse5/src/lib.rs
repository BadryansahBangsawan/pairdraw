//! parse5 8.0.1's HTML tokenizer and tree builder, ported line by line from
//! `node_modules/.bun/parse5@8.0.1/node_modules/parse5/dist` (MIT), with the named character
//! references taken from `entities@8`'s decode tree. The output is the tree parse5 builds:
//! element names and namespaces as parse5 reports them, text and comment nodes, and a template's
//! contents apart from its children.
//!
//! The port keeps parse5's structure: `common` is `dist/common`, `tokenizer` is
//! `dist/tokenizer`, `parser` is `dist/parser`, and `tree_adapters` is `dist/tree-adapters`.
//! Functions keep their parse5 names in snake case so each can be checked against the original.

#![forbid(unsafe_code)]

pub mod common;
pub mod parser;
pub mod tokenizer;
pub mod tree_adapters;
