// SPDX-License-Identifier: AGPL-3.0-only

//! Detection of domain names that look like other domain names.
//!
//! The crate gives evidence, never a verdict: it reports what a name decodes
//! to, which characters it contains and which other names it resembles, and
//! leaves the decision to the caller.
//!
//! Every Unicode-dependent result comes from one Unicode version. The
//! character data ICU4X supplies and the dataset this crate ships are both
//! Unicode 17.0.0.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod dataset;
pub mod idna2008;
pub mod legacy;
pub mod punycode;
pub mod skeleton;
pub mod uts46;

mod versions;

pub use versions::{versions, Versions};
