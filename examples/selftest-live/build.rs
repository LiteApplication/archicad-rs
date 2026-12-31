//! Stamps the build, so that a test run can tell which code Archicad loaded.

fn main() {
    println!("cargo::rerun-if-changed=../selftest/src");
    println!("cargo::rerun-if-changed=../../archicad/src");
    println!("cargo::rerun-if-changed=../../archicad/cpp");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    println!("cargo::rustc-env=SELFTEST_BUILD={now}");
}
