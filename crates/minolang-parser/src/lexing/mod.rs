use logos::Logos;

#[derive(Logos, Debug, PartialEq)]
#[logos(skip r"[ \t\n\f]+")] // Ignore this regex pattern between tokens
enum Token {
    // Tokens can be literal strings, of any length.
    #[regex("@[a-zA-Z]+")]
    Attribute,

    #[token("=")]
    Equals,

    // Or regular expressions.
    #[regex("stage")]
    Stage,

    #[regex("offset")]
    Offset,

    #[regex("objective")]
    Objective,

    // I have no clue how this regex works lmao <https://logos.maciej.codes/examples/json.html>
    #[regex(r#""([^"\\\x00-\x1F]|\\(["\\bnfrt/]|u[a-fA-F0-9]{4}))*""#, |lex| lex.slice().to_owned())]
    String(String),
}
