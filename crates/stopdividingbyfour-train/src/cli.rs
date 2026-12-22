use std::path::PathBuf;

use pico_args::Arguments;
use stopdividingbyfour_registry::TokenizerFamily;

pub const USAGE: &str = "usage:
  stopdividingbyfour-train sources [OWNER/REPO[=TOKENIZER]...]
  stopdividingbyfour-train identify TOKENIZER_JSON
  stopdividingbyfour-train resolve MODEL_ID...
  stopdividingbyfour-train labels --out DIR (TOKENIZER_ID... | --model MODEL_ID... | --all)
  stopdividingbyfour-train tokenizer (NAME... | --all | --family FAMILY)
  stopdividingbyfour-train evaluate (NAME... | --all | --family FAMILY)";

pub enum Command {
    Train(Selection),
    Evaluate(Selection),
    Sources(Vec<String>),
    Identify(PathBuf),
    Resolve(Vec<String>),
    Labels { targets: Targets, out: PathBuf },
}

pub enum Selection {
    AllTokenizers,
    Family(TokenizerFamily),
    Tokenizers(Vec<String>),
}

impl Selection {
    fn parse(names: &[String]) -> Option<Self> {
        Some(match names {
            [flag] if flag == "--all" => Self::AllTokenizers,
            [flag, family] if flag == "--family" => Self::Family(family.parse().ok()?),
            ids if valid_names(ids) => Self::Tokenizers(ids.to_vec()),
            _ => return None,
        })
    }
}

pub enum Targets {
    AllMeasured,
    Models(Vec<String>),
    Tokenizers(Vec<String>),
}

fn valid_names(names: &[String]) -> bool {
    !names.is_empty()
        && names
            .iter()
            .all(|name| !name.is_empty() && !name.starts_with('-'))
}

impl Command {
    pub fn parse(mut args: Arguments) -> Option<Self> {
        let command = args.subcommand().ok().flatten()?;
        let args = args
            .finish()
            .into_iter()
            .map(|s| s.into_string().ok())
            .collect::<Option<Vec<_>>>()?;
        match (command.as_str(), args.as_slice()) {
            ("sources", pins) if pins.is_empty() || valid_names(pins) => Some(Self::Sources(args)),
            ("identify", [path]) if valid_names(&args) => Some(Self::Identify(path.into())),
            ("resolve", models) if valid_names(models) => Some(Self::Resolve(args)),
            ("labels", [flag, out, names @ ..])
                if flag == "--out" && !out.is_empty() && !out.starts_with('-') =>
            {
                let targets = match names {
                    [flag] if flag == "--all" => Targets::AllMeasured,
                    [flag, models @ ..] if flag == "--model" && valid_names(models) => {
                        Targets::Models(models.to_vec())
                    }
                    ids if valid_names(ids) => Targets::Tokenizers(ids.to_vec()),
                    _ => return None,
                };
                Some(Self::Labels {
                    targets,
                    out: out.into(),
                })
            }
            ("tokenizer", names) => Selection::parse(names).map(Self::Train),
            ("evaluate", names) => Selection::parse(names).map(Self::Evaluate),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn parse(args: &[&str]) -> Option<Command> {
        Command::parse(Arguments::from_vec(args.iter().map(Into::into).collect()))
    }

    #[rstest]
    fn catalog_selection() {
        let command = parse(&["labels", "--out", "dir", "--model", "a", "b"]);
        let Some(Command::Labels {
            targets: Targets::Models(ids),
            out,
        }) = command
        else {
            panic!("expected a model selection");
        };
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(out, std::path::Path::new("dir"));
        let command = parse(&["labels", "--out", "dir", "a"]);
        assert!(
            matches!(command, Some(Command::Labels { targets: Targets::Tokenizers(ids), .. }) if ids == ["a"])
        );
    }

    #[rstest]
    fn tokenizer_selection() {
        assert!(matches!(
            parse(&["tokenizer", "--all"]),
            Some(Command::Train(Selection::AllTokenizers))
        ));
        assert!(
            matches!(parse(&["tokenizer", "b", "a"]), Some(Command::Train(Selection::Tokenizers(names))) if names == ["b", "a"])
        );
        assert!(matches!(
            parse(&["tokenizer", "--family", "wordpiece"]),
            Some(Command::Train(Selection::Family(
                TokenizerFamily::WordPiece
            )))
        ));
    }

    #[rstest]
    fn evaluate_selection() {
        assert!(
            matches!(parse(&["evaluate", "a"]), Some(Command::Evaluate(Selection::Tokenizers(names))) if names == ["a"])
        );
    }

    #[rstest]
    #[case::evaluate_empty(&["evaluate"])]
    #[case::resolve(&["resolve"])]
    #[case::labels_all_without_out(&["labels", "--all"])]
    #[case::labels_model_empty(&["labels", "--out", "dir", "--model"])]
    #[case::labels_all_with_extra(&["labels", "--out", "dir", "--all", "a"])]
    #[case::tokenizer_empty(&["tokenizer"])]
    #[case::help(&["--help"])]
    #[case::short_help(&["-h"])]
    #[case::tokenizer_help(&["tokenizer", "--help"])]
    #[case::tokenizer_short_help(&["tokenizer", "-h"])]
    #[case::tokenizer_unknown(&["tokenizer", "--unknown"])]
    #[case::tokenizer_name_unknown(&["tokenizer", "cl100k_base", "--unknown"])]
    #[case::tokenizer_family_missing(&["tokenizer", "--family"])]
    #[case::tokenizer_family_invalid(&["tokenizer", "--family", "invalid"])]
    #[case::tokenizer_all_and_family(&["tokenizer", "--all", "--family", "bpe"])]
    fn rejects_invalid_or_help_flags(#[case] flags: &[&str]) {
        assert!(parse(flags).is_none(), "expected None for {flags:?}");
    }
}
