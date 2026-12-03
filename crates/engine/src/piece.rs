use crate::rotation::{Orientation, piece_cells};
use bevy_color::Color;
use colored_text::StyledText;
use rkyv::{Archive, Deserialize, Serialize};

/// The seven standard tetromino shapes.
#[derive(
    Archive,
    Deserialize,
    Serialize,
    serde::Serialize,
    serde::Deserialize,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Debug,
    Hash,
)]
pub enum Piece {
    I,
    O,
    T,
    S,
    Z,
    J,
    L,
}

impl Piece {
    /// All seven pieces, used to seed a fresh bag.
    pub const ALL: [Piece; 7] = [
        Piece::I,
        Piece::O,
        Piece::T,
        Piece::S,
        Piece::Z,
        Piece::J,
        Piece::L,
    ];

    /// Single-letter label shown in the UI.
    pub fn label(self) -> char {
        match self {
            Piece::I => 'I',
            Piece::O => 'O',
            Piece::T => 'T',
            Piece::S => 'S',
            Piece::Z => 'Z',
            Piece::J => 'J',
            Piece::L => 'L',
        }
    }

    pub fn colored_label(self, horizontal_padding: usize) -> StyledText {
        use colored_text::Colorize;

        let pad = |i: &str| -> String {
            let mut s = String::new();

            for _ in 0..horizontal_padding {
                s.push(' ');
            }

            s.push_str(i);

            for _ in 0..horizontal_padding {
                s.push(' ');
            }

            s
        };

        match self {
            Piece::I => pad("I").on_cyan(),
            Piece::O => pad("O").on_yellow(),
            Piece::T => pad("T").on_magenta(),
            Piece::S => pad("S").on_green(),
            Piece::Z => pad("Z").on_red(),
            Piece::J => pad("J").on_blue(),
            Piece::L => pad("L").on_hsl(40.0, 0.0, 25.0),
        }
    }

    // TODO: We shouldn't mix logic and display like this
    /// Canonical color for the piece.
    pub fn color(self) -> Color {
        match self {
            Piece::I => Color::srgb(0.0, 0.94, 0.94),
            Piece::O => Color::srgb(0.94, 0.94, 0.0),
            Piece::T => Color::srgb(0.63, 0.0, 0.94),
            Piece::S => Color::srgb(0.0, 0.94, 0.0),
            Piece::Z => Color::srgb(0.94, 0.0, 0.0),
            Piece::J => Color::srgb(0.0, 0.0, 0.94),
            Piece::L => Color::srgb(0.94, 0.6, 0.0),
        }
    }

    pub fn cells(self, orientation: Orientation) -> [(i32, i32); 4] {
        piece_cells(self, orientation)
    }
}
