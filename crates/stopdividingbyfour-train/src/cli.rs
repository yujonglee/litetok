use pico_args::Arguments;

pub const USAGE: &str = "usage:
  stopdividingbyfour-train train [OWNER/REPO[=TOKENIZER_ID]...]
  stopdividingbyfour-train resolve MODEL_ID...";

pub enum Command {
    Train(Vec<Pin>),
    Resolve(Vec<String>),
}

/// A Hub repository to pin, and the tokenizer it belongs to if that was given.
#[derive(Debug, PartialEq)]
pub struct Pin {
    pub repo: String,
    pub id: Option<String>,
}

impl Pin {
    pub fn parse(arg: &str) -> Self {
        let (repo, id) = match arg.split_once('=') {
            Some((repo, id)) => (repo, Some(id.to_owned())),
            None => (arg, None),
        };
        Self {
            repo: repo.to_owned(),
            id,
        }
    }
}

impl Command {
    pub fn parse(mut args: Arguments) -> Option<Self> {
        let command = args.subcommand().ok().flatten()?;
        let args = args
            .finish()
            .into_iter()
            .map(|s| s.into_string().ok())
            .collect::<Option<Vec<_>>>()?;
        if args
            .iter()
            .any(|arg| arg.is_empty() || arg.starts_with('-'))
        {
            return None;
        }
        match command.as_str() {
            "train" => Some(Self::Train(
                args.iter().map(|arg| Pin::parse(arg)).collect(),
            )),
            "resolve" if !args.is_empty() => Some(Self::Resolve(args)),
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
    fn train_takes_repositories_with_optional_tokenizer_ids() {
        assert!(matches!(parse(&["train"]), Some(Command::Train(pins)) if pins.is_empty()));
        let Some(Command::Train(pins)) = parse(&["train", "org/a", "org/b=new-id"]) else {
            panic!("expected pins");
        };
        let pin = |repo: &str, id: Option<&str>| Pin {
            repo: repo.into(),
            id: id.map(Into::into),
        };
        assert_eq!(pins, [pin("org/a", None), pin("org/b", Some("new-id"))]);
    }

    #[rstest]
    fn resolve_takes_model_ids() {
        assert!(
            matches!(parse(&["resolve", "b", "a"]), Some(Command::Resolve(ids)) if ids == ["b", "a"])
        );
    }

    #[rstest]
    #[case::no_command(&[])]
    #[case::unknown_command(&["tokenizer", "llama3"])]
    #[case::resolve_nothing(&["resolve"])]
    #[case::help(&["--help"])]
    #[case::train_help(&["train", "--help"])]
    #[case::train_flag(&["train", "org/a", "--all"])]
    #[case::resolve_short_help(&["resolve", "-h"])]
    #[case::empty_argument(&["train", ""])]
    fn rejects_invalid_or_help_flags(#[case] flags: &[&str]) {
        assert!(parse(flags).is_none(), "expected None for {flags:?}");
    }
}
