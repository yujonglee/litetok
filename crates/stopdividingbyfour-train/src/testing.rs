//! Small workspaces and tokenizers for tests.

use std::{
    fs,
    path::{Path, PathBuf},
};

use stopdividingbyfour_registry::{sources::SourceLock, sources::LOCK, ModelCatalog};
use tempfile::TempDir;

use crate::{
    cli::Pin,
    dataset::{self, sha256_hex},
    error::Result,
    labels,
    sources::HubFile,
    workspace::{root, train, Files, Inputs, CACHE, FAMILIES, TOKENIZERS},
};

/// A request fit.
pub const REQUEST: &str = "claude-4.7-5.x";

/// The declarations of a few committed tokenizers, without their generated files.
pub fn copy(ids: &[&str]) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let catalog = ModelCatalog::read(ModelCatalog::bundled_dir()).unwrap();
    let mut files = vec!["crates/stopdividingbyfour-runtime/tests/golden.toml".into()];
    for &id in ids {
        let kind = &catalog.get(id).unwrap().kind;
        files.push(Path::new(FAMILIES).join(kind).join(format!("{id}.toml")));
        if id == REQUEST {
            let fit = Path::new(TOKENIZERS).join(id);
            files.extend([fit.join("tokenizer.toml"), fit.join("counts.json")]);
        } else {
            files.push(labels::file(id));
        }
    }
    for path in [labels::DIRECTORY, TOKENIZERS, FAMILIES] {
        fs::create_dir_all(dir.path().join(path)).unwrap();
    }
    for file in files {
        let target = dir.path().join(&file);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(root().join(file), target).unwrap();
    }
    let mut lock = SourceLock::read(ModelCatalog::bundled_dir()).unwrap();
    let kept = |id: &String| ids.contains(&id.as_str());
    lock.artifact.retain(|file| kept(&file.tokenizer));
    lock.fits.retain(|id, donor| kept(id) && kept(donor));
    write_lock(dir.path(), &lock);
    dir
}

pub fn write_lock(root: &Path, lock: &SourceLock) {
    let path = root.join(FAMILIES).join(LOCK);
    fs::write(path, toml::to_string(lock).unwrap()).unwrap();
}

pub fn read_lock(root: &Path) -> SourceLock {
    SourceLock::read(&root.join(FAMILIES)).unwrap()
}

pub fn inputs(root: &Path) -> Inputs {
    Inputs::read(root, dataset::committed().unwrap()).unwrap()
}

/// Stands in for the download of a pinned file. Returns its SHA-256.
pub fn cache(root: &Path, bytes: &[u8]) -> String {
    let sha256 = sha256_hex(bytes);
    let cache = root.join(CACHE);
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join(&sha256), bytes).unwrap();
    sha256
}

/// Every file below `dir`.
pub fn contents(dir: &Path) -> Files {
    let mut files = Files::new();
    for item in fs::read_dir(dir).unwrap() {
        let path = item.unwrap().path();
        if path.is_dir() {
            files.extend(contents(&path));
        } else {
            files.insert(path.clone(), fs::read(path).unwrap());
        }
    }
    files
}

pub fn generated(id: &str, file: &str) -> PathBuf {
    Path::new(TOKENIZERS).join(id).join("generated").join(file)
}

pub fn pins(args: &[&str]) -> Vec<Pin> {
    args.iter().map(|arg| Pin::parse(arg)).collect()
}

pub fn no_hub(repo: &str) -> Result<HubFile> {
    panic!("unexpected download of {repo}")
}

pub fn hub_file(bytes: &[u8]) -> HubFile {
    HubFile {
        revision: "a".repeat(40),
        file: "tokenizer.json",
        bytes: bytes.to_vec(),
    }
}

/// Runs `train` on the committed corpus. Every repository has the same tokenizer file.
pub fn train_with(root: &Path, args: &[&str], bytes: &[u8]) -> Result<()> {
    let corpus = dataset::committed()?;
    train(root, corpus, false, &pins(args), &|_| Ok(hub_file(bytes)))
}

/// A `tokenizer.json` with a token for each byte and for each merge.
pub fn byte_level(merges: &[(&str, &str)]) -> Vec<u8> {
    let printable = |b: u32| matches!(b, 0x21..=0x7e | 0xa1..=0xac | 0xae..=0xff);
    // GPT-2 shows the other bytes as the characters from U+0100.
    let shifted = (0..256)
        .filter(|&b| !printable(b))
        .zip(0x100..)
        .map(|x| x.1);
    let bytes = (0..256).filter(|&b| printable(b)).chain(shifted);
    let mut vocab: Vec<_> = bytes
        .map(|c| char::from_u32(c).unwrap().to_string())
        .collect();
    vocab.extend(merges.iter().map(|(a, b)| format!("{a}{b}")));
    let vocab: serde_json::Map<_, _> = vocab.into_iter().zip((0..).map(Into::into)).collect();
    let tokenizer = serde_json::json!({
        "version": "1.0",
        "pre_tokenizer": {
            "type": "ByteLevel",
            "add_prefix_space": false,
            "trim_offsets": true,
            "use_regex": false,
        },
        "model": {"type": "BPE", "vocab": vocab, "merges": merges},
    });
    serde_json::to_vec(&tokenizer).unwrap()
}

/// A `tokenizer.json` that splits text only at a few letters, which `linear-v1` cannot tell from
/// other letters.
pub fn letters() -> &'static [u8] {
    br#"{"version":"1.0","pre_tokenizer":{"type":"Split","pattern":{"Regex":"[qxzj]"},"behavior":"Isolated","invert":false},"model":{"type":"WordLevel","vocab":{"[UNK]":0,"q":1},"unk_token":"[UNK]"}}"#
}
