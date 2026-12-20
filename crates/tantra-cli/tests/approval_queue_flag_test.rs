//! Gap 0013: `tantra serve --approval-queue <N>` parsing and wiring.

use clap::Parser;
use tantra_cli::args::{Cli, CliArgs, Command, ServeArgs};

fn serve_args(extra: &[&str]) -> Result<ServeArgs, clap::Error> {
    let mut argv = vec!["tantra", "serve", "data"];
    argv.extend_from_slice(extra);
    let cli = Cli::try_parse_from(argv)?;
    let args: CliArgs = cli.into();
    match args.command {
        Command::Serve(a) => Ok(a),
        _ => panic!("expected serve"),
    }
}

#[test]
fn queue_is_off_by_default() {
    assert_eq!(serve_args(&[]).unwrap().approval_queue, None);
}

#[test]
fn queue_size_is_parsed() {
    assert_eq!(
        serve_args(&["--approval-queue", "50"])
            .unwrap()
            .approval_queue,
        Some(50)
    );
}

#[test]
fn zero_and_overflow_are_rejected() {
    assert!(serve_args(&["--approval-queue", "0"]).is_err());
    assert!(serve_args(&["--approval-queue", "10001"]).is_err());
}
