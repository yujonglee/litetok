use litetok_registry::TokenizerFamily;
use pico_args::Arguments;

pub const USAGE: &str =
    "usage: litetok-train tokenizer NAME... | tokenizer --all | tokenizer --family FAMILY";

pub enum Command {
    AllTokenizers,
    Family(TokenizerFamily),
    Tokenizers(Vec<String>),
}

impl Command {
    pub fn parse(mut args: Arguments) -> Option<Self> {
        let subcommand = args.subcommand().ok().flatten()?;
        match subcommand.as_str() {
            "tokenizer" => {
                let names: Vec<_> = args
                    .finish()
                    .into_iter()
                    .map(|name| name.into_string().ok())
                    .collect::<Option<_>>()?;
                match names.as_slice() {
                    [] => None,
                    [flag] if flag == "--all" => Some(Self::AllTokenizers),
                    [flag, family] if flag == "--family" => {
                        Some(Self::Family(family.parse().ok()?))
                    }
                    _ if names.iter().any(|name| name.starts_with('-')) => None,
                    _ => Some(Self::Tokenizers(names)),
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Option<Command> {
        Command::parse(Arguments::from_vec(args.iter().map(Into::into).collect()))
    }

    #[test]
    fn tokenizer_selection() {
        assert!(matches!(
            parse(&["tokenizer", "--all"]),
            Some(Command::AllTokenizers)
        ));
        assert!(
            matches!(parse(&["tokenizer", "b", "a"]), Some(Command::Tokenizers(names)) if names == ["b", "a"])
        );
        assert!(parse(&["tokenizer"]).is_none());
        assert!(matches!(
            parse(&["tokenizer", "--family", "wordpiece"]),
            Some(Command::Family(TokenizerFamily::WordPiece))
        ));
        for flags in [
            &["--help"][..],
            &["-h"],
            &["tokenizer", "--help"],
            &["tokenizer", "-h"],
            &["tokenizer", "--unknown"],
            &["tokenizer", "cl100k_base", "--unknown"],
            &["tokenizer", "--family"],
            &["tokenizer", "--family", "invalid"],
            &["tokenizer", "--all", "--family", "bpe"],
        ] {
            assert!(parse(flags).is_none(), "expected None for {flags:?}");
        }
    }
}
