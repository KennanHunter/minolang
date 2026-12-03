use proc_macro::{TokenStream, TokenTree};

const DATA_WIDTH: usize = 16;
const DATA_HEIGHT: usize = 32;

#[derive(Clone, Copy)]
enum Cell {
    Empty,
    Garbage,
    Piece(char),
}

/// Construct a `Board` from a visual layout at compile time.
///
/// Each character represents one cell:
/// - `+` — empty
/// - `x` / `X` — garbage
/// - `i` `o` `t` `s` `z` `j` `l` (case-insensitive) — settled piece
///
/// All rows must have the same width. Maximum size is 16×32.
///
/// # Example
/// ```ignore
/// let board = create_board! {
///     ++++
///     x++x
///     ++xx
/// };
/// ```
///
/// Requires `Board`, `BoardCell`, and `Piece` to be in scope at the call site.
#[proc_macro]
pub fn create_board(input: TokenStream) -> TokenStream {
    match parse_and_generate(input) {
        Ok(ts) => ts,
        Err(msg) => format!("compile_error!({msg:?})").parse().unwrap(),
    }
}

fn parse_and_generate(input: TokenStream) -> Result<TokenStream, String> {
    // Start with one empty row so `last_mut().unwrap()` is always safe.
    let mut rows: Vec<Vec<Cell>> = vec![vec![]];
    // usize::MAX guarantees the first real token always triggers a new-row check.
    let mut current_line: usize = usize::MAX;

    for tt in input {
        let line = tt.span().start().line();

        // `;` is an explicit row separator, enabling single-line use:
        //   create_board! { ++++; x++x; ++xx }
        // It also works alongside the span-based detection for multi-line use.
        if matches!(&tt, TokenTree::Punct(p) if p.as_char() == ';') {
            if !rows.last().unwrap().is_empty() {
                rows.push(Vec::new());
            }
            current_line = line;
            continue;
        }

        // When the source line changes, start a new row.
        // Only push if the current row is non-empty to avoid duplicate empty rows
        // when both `;` and a line change occur at the same boundary.
        if line != current_line {
            if !rows.last().unwrap().is_empty() {
                rows.push(Vec::new());
            }
            current_line = line;
        }

        // A multi-char ident like `zz` or `ttttt` (adjacent same letters merged by the
        // tokenizer into one token) is split into one cell per character.
        let cells = parse_token(&tt)?;
        rows.last_mut().unwrap().extend(cells);
    }

    rows.retain(|r| !r.is_empty());

    rows.reverse();

    if rows.is_empty() {
        return Err("create_board! requires at least one row of cells".into());
    }

    let height = rows.len();
    let width = rows[0].len();

    if width > DATA_WIDTH {
        return Err(format!("board width {width} exceeds maximum {DATA_WIDTH}"));
    }
    if height > DATA_HEIGHT {
        return Err(format!(
            "board height {height} exceeds maximum {DATA_HEIGHT}"
        ));
    }

    for (i, row) in rows.iter().enumerate() {
        if row.len() != width {
            return Err(format!("row {i} has {} cells, expected {width}", row.len()));
        }
    }

    // Only emit assignments for non-empty cells; the array starts fully zeroed to Empty.
    let mut assignments = String::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, cell) in row.iter().enumerate() {
            let rhs = match cell {
                Cell::Empty => continue,
                Cell::Garbage => "BoardCell::Garbage".into(),
                Cell::Piece(p) => format!("BoardCell::Piece(Piece::{p})"),
            };
            assignments.push_str(&format!("cells[{y}][{x}] = {rhs};\n"));
        }
    }

    let code = format!(
        "{{ \
            let mut cells = [[BoardCell::Empty; {DATA_WIDTH}]; {DATA_HEIGHT}]; \
            {assignments} \
            Board::create({width}, {height}, cells) \
        }}"
    );

    code.parse()
        .map_err(|e| format!("internal macro error: {e}"))
}

fn parse_token(tt: &TokenTree) -> Result<Vec<Cell>, String> {
    match tt {
        TokenTree::Punct(p) if p.as_char() == '+' => Ok(vec![Cell::Empty]),
        // Adjacent same-letter cells (e.g. `zz`, `ttttt`) are merged into one identifier
        // by the tokenizer; split them back into individual characters.
        TokenTree::Ident(ident) => ident.to_string().chars().map(parse_char).collect(),
        other => Err(format!("unexpected token '{other}' in create_board!")),
    }
}

fn parse_char(c: char) -> Result<Cell, String> {
    Ok(match c.to_ascii_uppercase() {
        'X' => Cell::Garbage,
        'I' => Cell::Piece('I'),
        'O' => Cell::Piece('O'),
        'T' => Cell::Piece('T'),
        'S' => Cell::Piece('S'),
        'Z' => Cell::Piece('Z'),
        'J' => Cell::Piece('J'),
        'L' => Cell::Piece('L'),
        other => {
            return Err(format!(
                "unknown cell '{other}' — use + (empty), x (garbage), or i/o/t/s/z/j/l (piece)"
            ));
        }
    })
}
