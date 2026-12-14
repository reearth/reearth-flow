use thiserror::Error;

/// Errors returned by the PLATEAU 6 generation-specific check actions.
#[derive(Error, Debug)]
pub(super) enum Plateau6ProcessorError {
    #[cfg_attr(not(feature = "new-geometry"), allow(dead_code))]
    #[error("Unshared Edge Extractor Factory error: {0}")]
    UnsharedEdgeExtractorFactory(String),
    #[error("Rule Based Validator Factory error: {0}")]
    RuleBasedValidatorFactory(String),
    #[error("Rule Based Validator error: {0}")]
    RuleBasedValidator(String),
}
