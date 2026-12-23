//! Gap 0013: `tantra serve --approval-queue <N>` parsing and wiring; runtime gap 0065 item 9:
//! `--approval-ttl-minutes` and `--order-retention-days`.

use clap::Parser;
use tantra_app::args::{Cli, CliArgs, Command, ServeArgs};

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

#[test]
fn approval_ttl_and_retention_are_off_by_default() {
    let args = serve_args(&[]).unwrap();
    assert_eq!(args.approval_ttl_minutes, None);
    assert_eq!(args.order_retention_days, None);
}

#[test]
fn approval_ttl_and_retention_are_parsed() {
    let args = serve_args(&[
        "--approval-ttl-minutes",
        "90",
        "--order-retention-days",
        "7",
    ])
    .unwrap();
    assert_eq!(args.approval_ttl_minutes, Some(90));
    assert_eq!(args.order_retention_days, Some(7));
}

#[test]
fn approval_ttl_and_retention_out_of_range_are_rejected() {
    assert!(serve_args(&["--approval-ttl-minutes", "0"]).is_err());
    assert!(serve_args(&["--approval-ttl-minutes", "1441"]).is_err());
    assert!(serve_args(&["--order-retention-days", "0"]).is_err());
    assert!(serve_args(&["--order-retention-days", "366"]).is_err());
}
