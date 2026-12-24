//! How a test suite reads: its cases, its claims, and what each one is about.
//!
//! The T rules and M1 each ask a different question of the same suite, and the
//! answers have to agree: a case T1 follows into another file is the case T2
//! follows a claim by, and what counts as an assertion for T2 is what T9 finds
//! missing. So the readings live here and the rules hold only their question.

pub mod added;
pub mod cases;
pub mod claim;
pub mod constant;
pub mod marker;
pub mod moved;
pub mod retired;
pub mod subject;
pub mod vocab;
pub mod weaker;
