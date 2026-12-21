use std::path::PathBuf;

use pico_args::Arguments;
use stopdividingbyfour_registry::TokenizerFamily;

pub const USAGE: &str = "usage:
  stopdividingbyfour-train resolve MODEL_ID...
  stopdividingbyfour-train labels --out DIR (TOKENIZER_ID... | --model MODEL_ID... | --all)
  stopdividingbyfour-train tokenizer (NAME... | --all | --family FAMILY)";

pub enum Command {
    Train(Selection),
    Resolve(Vec<String>),
    Labels { targets: Targets, out: PathBuf },
}

pub enum Selection {
    AllTokenizers,
    Family(TokenizerFamily),
    Tokenizers(Vec<String>),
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
            ("tokenizer", names) => Some(Self::Train(match names {
                [flag] if flag == "--all" => Selection::AllTokenizers,
                [flag, family] if flag == "--family" => Selection::Family(family.parse().ok()?),
                ids if valid_names(ids) => Selection::Tokenizers(args),
                _ => return None,
            })),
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
        for flags in [
            &["resolve"][..],
            &["labels", "--all"],
            &["labels", "--out", "dir", "--model"],
            &["labels", "--out", "dir", "--all", "a"],
        ] {
            assert!(parse(flags).is_none(), "expected None for {flags:?}");
        }
    }

    #[test]
    fn tokenizer_selection() {
        assert!(matches!(
            parse(&["tokenizer", "--all"]),
            Some(Command::Train(Selection::AllTokenizers))
        ));
        assert!(
            matches!(parse(&["tokenizer", "b", "a"]), Some(Command::Train(Selection::Tokenizers(names))) if names == ["b", "a"])
        );
        assert!(parse(&["tokenizer"]).is_none());
        assert!(matches!(
            parse(&["tokenizer", "--family", "wordpiece"]),
            Some(Command::Train(Selection::Family(
                TokenizerFamily::WordPiece
            )))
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
