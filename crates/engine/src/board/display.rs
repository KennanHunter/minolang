use crate::board::{Board, BoardSection, ReadBoard};
use std::fmt::{Display, Formatter, Write};

const HORIZONTAL_PADDING: usize = 1;

fn display_board(f: &mut Formatter, b: impl ReadBoard) -> std::fmt::Result {
    f.write_char('\n')?;

    // top row
    f.write_char('┍')?;

    for _ in 0..b.width() {
        for _ in 0..HORIZONTAL_PADDING {
            f.write_char('━')?;
        }

        f.write_char('━')?;

        for _ in 0..HORIZONTAL_PADDING {
            f.write_char('━')?;
        }
    }

    f.write_char('┑')?;

    f.write_char('\n')?;

    for row in b.rows_top_to_bottom() {
        f.write_char('┃')?;

        for cell in row.iter() {
            match cell {
                crate::board::BoardCell::Empty => {
                    for _ in 0..HORIZONTAL_PADDING {
                        f.write_char(' ')?;
                    }
                    f.write_char(' ')?;
                    for _ in 0..HORIZONTAL_PADDING {
                        f.write_char(' ')?;
                    }
                }
                crate::board::BoardCell::Piece(piece) => {
                    let label = piece
                        .colored_label(HORIZONTAL_PADDING)
                        .render(colored_text::RenderTarget::Stdout);

                    f.write_str(&label)?;
                }
                crate::board::BoardCell::Garbage => {
                    for _ in 0..HORIZONTAL_PADDING {
                        f.write_char(' ')?;
                    }
                    f.write_char('▒')?;
                    for _ in 0..HORIZONTAL_PADDING {
                        f.write_char(' ')?;
                    }
                }
            };
        }

        f.write_char('┃')?;
        f.write_char('\n')?;
    }

    // bottom row
    f.write_char('┕')?;

    for _ in 0..b.width() {
        for _ in 0..HORIZONTAL_PADDING {
            f.write_char('━')?;
        }

        f.write_char('━')?;

        for _ in 0..HORIZONTAL_PADDING {
            f.write_char('━')?;
        }
    }

    f.write_char('┙')?;

    f.write_char('\n')?;

    Ok(())
}

impl Display for BoardSection<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Board segment {} wide {} tall offset from base by x: {} y: {}",
            self.width(),
            self.height(),
            self.x_offset(),
            self.y_offset()
        )?;

        display_board(f, self)
    }
}

impl Display for Board {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "Board {} wide {} tall", self.width(), self.height())?;

        display_board(f, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::BoardCell;
    use crate::piece::Piece;
    use engine_macros::create_board;

    #[test]
    fn display_tki() {
        let mut a: Board = create_board! {
            ++++++++++;
            +++z+ss++j;
            oozzsstttj;
            ooziiiitjj;
        };

        eprintln!("{}", &a);

        eprintln!("Clearing {} lines", a.clear_lines());

        eprintln!("Post clear\n{}", a);
    }
}
