use std::backtrace::Backtrace;

#[derive(thiserror::Error, Debug)]
pub enum BoardReadError {
    #[error(
        "Tried to access a width {requested_dimension} that was out of bounds of max {max_dimension}"
    )]
    XDimensionOutOfBounds {
        requested_dimension: usize,
        max_dimension: usize,
        backtrace: Backtrace,
    },
    #[error(
        "Tried to access a height {requested_dimension} that was out of bounds of max {max_dimension}"
    )]
    YDimensionOutOfBounds {
        requested_dimension: usize,
        max_dimension: usize,
        backtrace: Backtrace,
    },
}
