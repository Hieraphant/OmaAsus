//! Small non-graphical client. Only --mock can execute in H009.
#![forbid(unsafe_code)]
use fa617nt_execution::Outcome;
use fa617nt_hardware::{Client, Mock, PHYSICAL_ENABLED, USAGE, parse_args};
use std::process::ExitCode;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if args == ["status"] {
        println!("Physical execution enabled = {PHYSICAL_ENABLED}");
        return ExitCode::SUCCESS;
    }
    let mock = args[0] == "--mock";
    if mock {
        args.remove(0);
    }
    let request = match parse_args(&args) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = if mock {
        eprintln!("Isolated mock hardware");
        Ok(Mock::default().execute(request))
    } else {
        Client::submit(request)
            .await
            .map(|response| response.report)
    };
    let report = match result {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let mut success = true;
    for item in report.items {
        println!(
            "{:?}\t{}\t{}\t{}",
            item.outcome, item.key, item.value, item.reason
        );
        success &= matches!(
            item.outcome,
            Outcome::Applied | Outcome::Unverified | Outcome::Pending
        );
    }
    if success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
