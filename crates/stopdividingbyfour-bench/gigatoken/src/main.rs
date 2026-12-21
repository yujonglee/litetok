use stopdividingbyfour_bench::Result;

fn main() -> Result<()> {
    stopdividingbyfour_bench::run("gigatoken", "gigatoken", stopdividingbyfour_bench_gigatoken::load)
}
