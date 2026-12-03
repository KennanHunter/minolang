use minolang::error::ErrorDisplay;
use minolang::parser::parse_tokens;
use minolang::source::Source;
use minolang::tokenizer::generate_tokens;

#[test]
fn parse_description() {
    let source = Source::from(include_str!("./patterns/dt-cannon.mino").to_owned());

    let tokens = match generate_tokens(source.clone()) {
        Ok(tokens) => tokens,
        Err(errors) => {
            for err in errors {
                eprintln!("{}", err.display(source.clone()));
            }
            panic!("invalid")
        }
    };

    eprintln!("Tokens: {tokens:#?}");

    let syntax_tree = match parse_tokens(tokens) {
        Ok(tree) => tree,
        Err(err) => {
            eprintln!("{}", err.display(source));

            panic!("invalid")
        }
    };

    eprintln!("Syntax tree: {syntax_tree:#?}");
}
