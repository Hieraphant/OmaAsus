//! System service entry point. No user-supplied paths or command options.
#![forbid(unsafe_code)]
#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    if std::env::args_os().len() != 1 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "No helper arguments supported",
        ));
    }
    fa617nt_hardware::serve().await
}
