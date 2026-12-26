use core::fmt;

/// Invalid statement, message or protocol transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Wrong number of tables, evaluation values, batch claims or weights.
    InputCount,
    /// An input ID lies outside the declared range or has an unsupported field.
    InvalidInput,
    /// Invalid gate reference, unsupported output shape or incompatible prover strategy.
    InvalidGate,
    /// The circuit or proposed forms fail the formal cubic identity requirements.
    Expression,
    /// A size, work budget or worker setting lies outside the supported limits,
    /// or a checked reservation failed.
    ResourceLimit,
    /// Inconsistent table dimensions, point length, packed layout or fold delay.
    Dimension,
    /// A message is already waiting for a challenge.
    PendingRound,
    /// No message has been fixed for this challenge.
    MissingRound,
    /// The last variable has already been bound.
    Finished,
    /// The protocol still has unbound variables.
    Incomplete,
    /// The degree exceeds the circuit's bound.
    Degree,
    /// A compressed message has the wrong number of elements.
    Width,
    /// The two endpoint evaluations do not sum to the current claim.
    Endpoints,
    /// The terminal circuit value disagrees with the independent openings,
    /// or the local driver found a different opening, even for an unused input.
    Terminal,
}

impl fmt::Display for Error {
    /// Describes the rejected input or operation.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InputCount => "wrong number of inputs",
            Self::InvalidInput => "invalid input ID or field",
            Self::Expression => "linear forms do not match circuit",
            Self::InvalidGate => "invalid gate, output or prover strategy",
            Self::ResourceLimit => "resource limit exceeded",
            Self::Dimension => "invalid dimension, packed layout or fold delay",
            Self::PendingRound => "message already pending",
            Self::MissingRound => "challenge before message",
            Self::Finished => "no rounds remain",
            Self::Incomplete => "unbound variables remain",
            Self::Width => "incorrect compressed message length",
            Self::Degree => "round degree too large",
            Self::Endpoints => "endpoint sum mismatch",
            Self::Terminal => "terminal evaluation mismatch",
        })
    }
}

impl core::error::Error for Error {}
