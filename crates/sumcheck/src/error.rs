use core::fmt;

/// Invalid statement, message or protocol transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Wrong number of tables, evaluation values, batch claims or weights.
    InputCount,
    /// An input ID lies outside the declared range or has an unsupported field.
    InvalidInput,
    /// A gate refers forward or a requested output is missing or incompatible.
    InvalidGate,
    /// The declared linear forms do not multiply to the original circuit polynomial.
    Expression,
    /// A dimension or circuit exceeds the supported resource bounds.
    ResourceLimit,
    /// A table has the wrong number of variables.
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
    /// Independent inputs disagree with the terminal circuit value.
    Terminal,
}

impl fmt::Display for Error {
    /// Describes the rejected input or operation.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InputCount => "wrong number of inputs",
            Self::InvalidInput => "invalid input ID or field",
            Self::Expression => "linear forms do not match circuit",
            Self::InvalidGate => "invalid gate reference or unsupported output",
            Self::ResourceLimit => "resource limit exceeded",
            Self::Dimension => "table dimension mismatch",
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
