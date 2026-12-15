use litetok_bench::Result;

fn main() -> Result<()> {
    litetok_bench::run("gigatoken", "gigatoken", litetok_bench_gigatoken::load)
}
