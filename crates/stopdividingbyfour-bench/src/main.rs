use stopdividingbyfour_bench::Result;

fn main() -> Result<()> {
    stopdividingbyfour_bench::run(
        "stopdividingbyfour",
        "stopdividingbyfour, hf, tokie, tiktoken, noop",
        stopdividingbyfour_bench::engines::load,
    )
}
