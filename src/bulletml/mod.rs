//! Interpréteur BulletML : un langage XML de description de motifs de tir,
//! créé par Kenta Cho (ABA Games). Lecture ([`parse`]), expressions
//! ([`expr`]) et exécution image par image ([`runner`]).

pub mod expr;
pub mod morph;
pub mod parse;
pub mod runner;

pub use parse::{Program, Shape, Tint, TintSpec};
pub use runner::{Ctx, Mover, Runner, Shot, aim_angle, direction_vec};
