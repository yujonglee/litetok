use litetok_bench::Result;

fn main() -> Result<()> {
    litetok_bench::run(
        "litetok",
        "litetok, hf, tokie, tiktoken, noop",
        litetok_bench::engines::load,
    )
}
