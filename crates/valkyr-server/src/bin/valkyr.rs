//! `valkyr`: command line tool for valkyr-server (init, run, simulate,
//! verify-webhook, review). Run `valkyr help` for usage.

#![forbid(unsafe_code)]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = valkyr_server::cli::run(&args, &mut std::io::stdout(), &mut std::io::stderr());
    std::process::exit(code);
}
