//! Proofs of a Modelica model's requirements over its sampled run: rumoca's DAE as the equations of
//! one instant, solved in order, its plant enclosed over sets of states.

pub mod affine;
pub mod causal;
pub mod enclose;
pub mod model;
pub mod point;
pub mod reach;
pub mod slope;
pub mod tape;

#[cfg(test)]
mod tests;
